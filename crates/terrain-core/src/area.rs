//! L3: block columns. Every column is a pure function of the continent data, the settings
//! and its own coordinates (plus its 4 neighbours, sampled the same way), so any area can
//! be generated in any order and line up exactly with its neighbours.

use rayon::prelude::*;
use serde::Serialize;

use crate::canyon::{self, Part};
use crate::continent::{ground_at, Continent, RiverHit, RIVER_FADE};
use crate::detail::{tiles_for, TileSet, Warp};
use crate::grid::{bicubic, bilinear};
use crate::landforms::{Chalk, Dunes, Feature, Outcrops, Pool, Pools};
use crate::layout::Blend;
use crate::noise::{hash01, lerp, smoothstep, Simplex};
use crate::params::{Biome, BiomeInputs, EngineConstants, Landform, Settings};

/// The dunes' share of the blend at which a sand sea's rules start taking over, outside its
/// border (where the share is 0.5).
const SAND_SEA_REACH: f32 = 0.3;

/// A column's regions (`biomes` by region) with a sand sea's share raised near its border. A
/// sand sea is dunes to its border: inside it, its neighbours' rules (rougher ground, cliff
/// bands, gullies, other surfaces, climates and plants) give way to its own, and the change to
/// theirs happens over a short way outside it instead of across the whole blend band.
pub(crate) fn sand_sea(mut b: Blend, biomes: &[Biome]) -> Blend {
    let is_dunes = |k: u16| biomes.get(k as usize).is_some_and(|b| b.landform == Landform::Dunes);
    let dunes: f32 = (0..b.len).filter(|&i| is_dunes(b.k[i])).map(|i| b.w[i]).sum();
    if dunes >= 1.0 || dunes <= SAND_SEA_REACH {
        return b;
    }
    // Weight 0.5 is the border; SAND_SEA_REACH is about a quarter of the band outside it.
    let to = dunes + smoothstep(SAND_SEA_REACH, 0.5, dunes) * (1.0 - dunes);
    for i in 0..b.len {
        b.w[i] *= if is_dunes(b.k[i]) { to / dunes } else { (1.0 - to) / (1.0 - dunes) };
    }
    b
}

/// Surface materials. The tuner maps these to textures and the mod to block states.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// Turf: grass over dirt.
    Grass = 0,
    /// Bare stone: slopes too steep to hold soil, and outcrops through thin soil.
    Stone = 1,
    /// Snow that lies all year: above the snowline, and on a glacier's upper reaches.
    Snow = 2,
    /// Pale sand: beaches, dunes and drifts, hot deserts, shallow sea beds, big warm rivers' beds.
    Sand = 3,
    /// Red sand: canyon floors, red dunes, the red patches of hot deserts and of the savanna.
    RedSand = 4,
    /// Gravel: river, lake and sea beds, scree, shingle, moraine and desert pavement.
    Gravel = 5,
    /// Dark volcanic rock: a volcano's bare slopes, shores and sea bed, and formations made of it.
    Basalt = 6,
    /// Mud: deep or boggy lake beds, mangrove swamps, the rims of bog pools, cold wet flats.
    Mud = 7,
    /// Moorland, and the floor under conifers: podzol over dirt.
    Moor = 8,
    /// Waterlogged ground, moss over mud: bogs, wet flats beside water, mossy hollows.
    Marsh = 9,
    /// Thin, dry soil (coarse dirt): dry grassland, cold deserts, bare patches.
    CoarseDirt = 10,
    /// Andesite, in patches among exposed stone.
    Andesite = 11,
    /// Tuff, in patches among exposed stone.
    Tuff = 12,
    /// Canyon rock: coloured beds by height (`canyon::band`), top to bottom.
    Strata = 13,
    /// A canyon formation's hard cap: red sandstone over the coloured beds.
    Caprock = 14,
    /// Bare chalk.
    Chalk = 15,
    /// Chalk downs: short turf over chalk, which shows wherever the ground is cut.
    Downs = 16,
    /// Granite outcrops.
    Granite = 17,
    /// Pale dolomite: banded calcite and diorite (the Dolomites).
    Dolomite = 18,
    /// Grey limestone: banded stone, andesite and tuff (karst towers).
    Limestone = 19,
    /// A salt pan: white crust over sand, where a desert basin's lake dried out.
    Salt = 20,
    /// Glacier ice: packed ice over blue ice.
    Ice = 21,
    /// A coral reef: coral blocks of every colour over sandstone.
    Coral = 22,
    /// Pale yellow sandstone in beds (the Dells' walls).
    Sandstone = 23,
}

/// Each material's name (by id): what a plant's soils and the tuner's textures call it.
pub const MATERIAL_NAMES: [&str; 24] = [
    "grass",
    "stone",
    "snow",
    "sand",
    "red_sand",
    "gravel",
    "basalt",
    "mud",
    "moor",
    "marsh",
    "coarse_dirt",
    "andesite",
    "tuff",
    "strata",
    "caprock",
    "chalk",
    "downs",
    "granite",
    "dolomite",
    "limestone",
    "salt",
    "ice",
    "coral",
    "sandstone",
];

/// Each material's colour on maps (by id), roughly as it looks in the game.
pub const MATERIAL_COLOURS: [[u8; 3]; 24] = [
    [96, 150, 70],
    [128, 128, 128],
    [240, 240, 245],
    [218, 205, 160],
    [190, 110, 60],
    [140, 134, 128],
    [60, 58, 60],
    [100, 84, 64],
    [120, 96, 80],
    [110, 128, 70],
    [130, 100, 70],
    [110, 112, 112],
    [104, 110, 96],
    [170, 90, 50],
    [150, 70, 40],
    [235, 235, 228],
    [90, 140, 64],
    [160, 110, 95],
    [222, 218, 205],
    [150, 150, 146],
    [252, 252, 250],
    [150, 185, 235],
    [225, 110, 140],
    [214, 196, 140],
];

impl Material {
    /// The material with this id (stone for an unknown one).
    pub fn from_u8(id: u8) -> Material {
        use Material::*;
        [
            Grass, Stone, Snow, Sand, RedSand, Gravel, Basalt, Mud, Moor, Marsh, CoarseDirt, Andesite, Tuff, Strata,
            Caprock, Chalk, Downs, Granite, Dolomite, Limestone, Salt, Ice, Coral, Sandstone,
        ]
        .get(id as usize)
        .copied()
        .unwrap_or(Stone)
    }

    /// Soil-like materials get partial-block layers; rock stays whole blocks.
    pub fn is_soil(self) -> bool {
        !matches!(
            self,
            Material::Stone
                | Material::Basalt
                | Material::Andesite
                | Material::Tuff
                | Material::Strata
                | Material::Caprock
                | Material::Chalk
                | Material::Granite
                | Material::Dolomite
                | Material::Limestone
                | Material::Salt
                | Material::Ice
                | Material::Coral
                | Material::Sandstone
        )
    }

    /// Rock whose blocks below the surface follow the canyon's coloured beds (or its pale or
    /// grey ones).
    pub fn is_banded(self) -> bool {
        matches!(
            self,
            Material::Strata | Material::Caprock | Material::Dolomite | Material::Limestone | Material::Sandstone
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum WaterKind {
    #[default]
    None,
    Ocean,
    Lake,
    River,
}

/// Everything about one column before neighbours are taken into account.
#[derive(Clone, Copy, Default)]
struct Raw {
    h: f32,
    /// Candidate water surface (a whole Y level) or NaN.
    water: f32,
    kind: WaterKind,
    /// 1 at the channel edge, falling to 0 at the outer edge of the bank zone.
    bank: f32,
    /// Water level of the river this column is beside (NaN if none).
    river_level: f32,
    big_river: bool,
    wet: bool,
    hard: f32,
    volc: f32,
    coast: f32,
    glac: f32,
    /// Sea-level mean temperature (°C), rainfall (mm/yr), water table and smoothing here.
    temp0: f32,
    precip: f32,
    water_table: f32,
    smoothness: f32,
    /// The surface rules here, blended between biomes.
    lapse: f32,
    snowline: f32,
    alpine: f32,
    bare_slope: f32,
    soil_depth: f32,
    /// How red a hot desert's sand is (`EngineConstants::sand_red`).
    sand_red: f32,
    /// How much of a canyon biome this is (0–1), and which part of a formation.
    canyon: f32,
    part: Part,
    /// How much of each other landform this is (0–1).
    plateau: f32,
    dunes: f32,
    savanna: f32,
    peat: f32,
    chalk: f32,
    /// Dune relief here (blocks), as a share of the full dune height, and how red the sand is.
    dune_rise: f32,
    dune_rel: f32,
    red: f32,
    sand_cover: f32,
    /// How much wind-blown sand drifts here outside a sand sea (the engine's dunes, 0–1).
    drift: f32,
    /// Savanna: share of bare earth.
    bare: f32,
    /// Canyon formations: their rock (`CanyonRules::rock`) and how green their tops are.
    rock: u8,
    green: f32,
    /// How much of a keys biome this is (0–1), the distance inland from its ragged shore
    /// (blocks, negative at sea) and how wide its beaches are (blocks).
    keys: f32,
    shore_d: f32,
    beach: f32,
    /// How much of a mangrove swamp this is (0–1): a mud bed or mudbank.
    swamp: f32,
    /// Lagoon: 1 on the lagoon's floor, 2 on the reef (coral), 0 elsewhere.
    lagoon: u8,
    /// Ice here (a glacier's or an iceberg's), blocks thick.
    ice: f32,
    /// A salt pan: a lake's bed dried out.
    salt: bool,
    feature: Feature,
    /// Block position, for material patterns.
    x: f32,
    z: f32,
    /// How far river carving raised this column above the ground (it should only cut).
    lifted: f32,
}

impl Raw {
    /// Water surface if this column actually holds water: at least one block above its bed.
    fn water_level(&self) -> Option<f32> {
        (self.water.is_finite() && self.h.floor() < self.water).then_some(self.water)
    }
}

/// Figures about one generated area, for the tuner's readout and the tests.
#[derive(Clone, Debug, Serialize)]
pub struct AreaStats {
    /// How long the area took to generate, in milliseconds.
    pub ms: f64,
    /// The lowest surface top in it (Y): solid ground, or the bed under water.
    pub min_y: f32,
    /// The highest surface top in it (Y).
    pub max_y: f32,
    /// Share of its columns that hold water.
    pub water_fraction: f32,
    /// Share of its dry columns whose top is a partial block (layers), not a whole one.
    pub partial_fraction: f32,
    /// Mean slope of dry ground in degrees, over 4-block baselines. Real mountain regions
    /// average roughly 15–30°; a quick check that relief and valley spacing are plausible.
    pub mean_slope_deg: f32,
    /// Share of dry columns raised a block or more only to hold neighbouring water in: walls
    /// around water that sits higher than the ground. Should be near zero.
    pub held_fraction: f32,
    /// Share of columns that river carving raised a block or more above the ground (levees,
    /// causeways). Should be zero.
    pub lifted_fraction: f32,
}

/// A rectangle of finished columns, stored as parallel arrays (row-major, x fastest).
pub struct Area {
    /// Block x of its west edge (its first column).
    pub x0: i32,
    /// Block z of its north edge (its first row).
    pub z0: i32,
    /// Samples across, along x: `w` × `stride` blocks.
    pub w: usize,
    /// Samples down, along z: `h` × `stride` blocks.
    pub h: usize,
    /// Blocks between samples: 1 for real blocks, more for a level-of-detail overview where
    /// each sample stands for a `stride` × `stride` patch.
    pub stride: i32,
    /// Top of the solid surface. Fractions in 1/8 are partial-block layers.
    pub top: Vec<f32>,
    /// Water surface Y (a whole level), NaN for dry columns.
    pub water: Vec<f32>,
    /// Surface material per column: a [`Material`] id.
    pub mat: Vec<u8>,
    /// Blocks of soil-type material below the surface block before stone.
    pub soil: Vec<u8>,
    /// Two bytes per column: temperature + 64 (°C) and precipitation / 16 (mm/yr).
    pub climate: Vec<u8>,
    /// Whether the column is above the snowline: colder than the snowline's temperature before
    /// the surface rules' dither moves it, where snow covers most of the ground. False under water.
    pub above_snowline: Vec<bool>,
    /// Diagnostics: how many blocks the column was raised only to hold neighbouring water in
    /// (0 if less than one; see `AreaStats::held_fraction`).
    pub held: Vec<u8>,
    /// Figures about the whole area: timing, heights, water and slopes.
    pub stats: AreaStats,
}

struct Ctx<'a> {
    c: &'a Continent,
    s: &'a Settings,
    warp: Warp,
    detail: Simplex,
    /// Fine-erosion tiles; only for real blocks (the overview is too coarse to show them).
    tiles: Option<TileSet>,
    /// Each region's biome, as the settings have it now.
    biomes: Vec<Biome>,
    /// Each region's landform details.
    feats: Vec<Feats>,
}

/// One region's landform details, built once per area.
#[derive(Default)]
struct Feats {
    canyon: Option<canyon::Field>,
    dunes: Option<Dunes>,
    outcrops: Option<Outcrops>,
    pools: Option<Pools>,
    chalk: Option<Chalk>,
}

impl Feats {
    fn of(b: &Biome, seed: u32, mpb: f32) -> Self {
        let mut f = Feats::default();
        match b.landform {
            Landform::Canyon => f.canyon = Some(canyon::Field::new(seed ^ 0xCA27_0000, &b.canyon, mpb)),
            Landform::Dunes => f.dunes = Some(Dunes::new(seed, &b.dunes, mpb)),
            Landform::Savanna => f.outcrops = Outcrops::new(seed, &b.savanna, mpb),
            Landform::Peatland => f.pools = Pools::new(seed, &b.peat, mpb),
            Landform::ChalkCoast => f.chalk = Some(Chalk::new(seed, &b.chalk, mpb)),
            Landform::Ranges | Landform::Fjords | Landform::Keys | Landform::Lagoon | Landform::Plateau => {}
        }
        f
    }
}

/// A column's place, as the steps of [`Ctx::sample`] read it: where the column is, the biomes
/// blended there and what the continent holds there. None of it changes while the column is
/// made.
struct Place {
    /// The column's centre (blocks).
    fx: f64,
    fz: f64,
    /// The centre after the domain warp, where the continent is looked up: in blocks, and in
    /// grid cells.
    wx: f32,
    wz: f32,
    gx: f32,
    gz: f32,
    /// The regions here and their weights, as the layout has them.
    regions: Blend,
    /// The same with a sand sea's share raised near its border (see [`sand_sea`]): what the
    /// biomes' values and the landforms' shares are mixed by.
    blend: Blend,
    /// The engine constants of the biomes here, mixed by `blend`.
    engine: EngineConstants,
    /// The continent's slope here (blocks per block).
    slope_c: f32,
    /// The nearest river, if the column is in its channel, on its banks or just beyond them.
    river: Option<RiverHit>,
    /// How much fine detail the ground keeps this near a river, and this near any water: 0 at
    /// the water, 1 away from it.
    river_calm: f32,
    calm: f32,
    /// The simulated ground as it lies under a lake's water, and the surface that decides
    /// where a lake's water ends (NaN away from lakes): see `ground_at`.
    bed: f32,
    shore: f32,
}

impl<'a> Ctx<'a> {
    fn new(c: &'a Continent, s: &'a Settings) -> Self {
        let biomes = c.region_biomes(s);
        let mpb = s.world.meters_per_block;
        let feats = biomes.iter().map(|b| Feats::of(b, s.seed, mpb)).collect();
        Self { c, s, warp: Warp::new(s), detail: Simplex::new(s.seed ^ 0xC0DE_0003), tiles: None, biomes, feats }
    }

    /// The column at block (x, z) by itself, before its neighbours are taken into account (see
    /// [`finish`]). Every step works on the ground the steps before it left, so the order they
    /// run in is part of the result.
    fn sample(&self, x: i32, z: i32) -> Raw {
        let (place, mut raw) = self.place(x, z);

        // Fine detail first, on the simulated ground: gullies, then roughness, then the cliffs
        // that step and raise what those left. Drifts come last because sand gathers by the
        // height and warmth of the ground the cliffs made.
        self.add_gullies(&place, &mut raw);
        if self.s.stages.detail {
            self.add_roughness(&place, &mut raw);
            self.add_cliff_bands(&place, &mut raw);
            self.add_sea_cliffs(&place, &mut raw);
            self.add_drifts(&place, &mut raw);
        }

        // Then the landforms. Where regions of two meet, a later one stands on what an earlier
        // one built, and a plateau's rock replaces a canyon's. The three that shape a coast
        // (chalk cliffs, keys, lagoon) come last: they work from the height the others reached,
        // and the keys and the lagoon replace it.
        self.add_canyon_formations(&place, &mut raw);
        self.add_plateau(&place, &mut raw);
        self.add_dunes(&place, &mut raw);
        self.add_outcrops(&place, &mut raw);
        let pool = self.add_peatland(&place, &mut raw);
        self.add_chalk_coast(&place, &mut raw);
        self.add_keys(&place, &mut raw);
        self.add_lagoon(&place, &mut raw);

        // Water and ice last, each on what the one before left: a river cuts its channel; a
        // lake floods what lies under its level, a river's channel included; a bog pool fills
        // only where neither left water; a glacier buries ground and water alike; and the sea
        // takes whatever is still dry and below it.
        carve_river(place.river, &mut raw);
        self.fill_lake(&place, &mut raw);
        self.fill_pool(pool, &mut raw);
        self.add_glacier(&place, &mut raw);
        self.fill_sea(&place, &mut raw);
        raw
    }

    /// Looks up block (x, z): its place, and the column as the simulation left it there, with
    /// its biomes' climate and surface rules and nothing yet added to its ground.
    fn place(&self, x: i32, z: i32) -> (Place, Raw) {
        let c = self.c;
        let (fx, fz) = (x as f64 + 0.5, z as f64 + 0.5);
        // This column's biome: the regions around it, blended, a sand sea keeping its own.
        let regions = c.layout.blend(fx as f32, fz as f32);
        let blend = sand_sea(regions, &self.biomes);
        let engine = EngineConstants::mix(blend.iter().map(|(k, w)| (&self.biomes[k].engine, w)));
        let bi = BiomeInputs::mix(blend.iter().map(|(k, w)| (&self.biomes[k].inputs, w)));
        // Canyon formations reach a little way past their border wherever they stand, coloured
        // as canyon rock, so their weight is the plain blend's.
        let canyon_w = self.weight_of(&regions, Landform::Canyon);
        // Warp the lookup position so valleys, rivers and lakes bend together.
        let (wx, wz) = self.warp.apply(fx, fz);
        let (gx, gz) = (wx / c.cell - 0.5, wz / c.cell - 0.5);
        let n = c.n;
        let (h, bed, shore) = ground_at(&c.height, &c.shore, &c.lake_zone, n, gx, gz);
        let hard = bilinear(&c.hardness, n, gx, gz);
        // Ragged lava-field edges instead of the cone's perfect circle.
        let volc = bilinear(&c.volcanic, n, gx, gz) + 0.12 * self.detail.fbm(fx / 90.0 + 300.0, fz / 90.0, 3);
        let slope_c = bilinear(&c.slope, n, gx, gz);
        let coast = bilinear(&c.coast_dist, n, gx, gz);
        let glac = bilinear(&c.glaciation, n, gx, gz);

        // Near water, fine detail fades out so rivers and lakes lie in the ground their levels
        // were worked out from. Otherwise roughness and gullies leave water standing higher
        // than its banks, held up by walls.
        let river = c.nearest_river(wx, wz);
        let river_calm = river.map_or(1.0, |r| smoothstep(0.0, r.bank + RIVER_FADE, r.d - 0.5 * r.width));
        let lake_calm = 1.0 - bilinear(&c.lake_zone, n, gx, gz);
        let calm = river_calm * lake_calm;

        let raw = Raw {
            h,
            water: f32::NAN,
            river_level: f32::NAN,
            hard,
            volc,
            coast,
            glac,
            temp0: bi.temperature_c,
            precip: bi.precipitation_mm,
            water_table: bi.water_table,
            smoothness: bi.smoothness,
            lapse: engine.lapse_c_per_km,
            snowline: engine.snowline_c,
            alpine: engine.alpine_c,
            bare_slope: engine.bare_slope_deg,
            soil_depth: engine.soil_depth,
            sand_red: engine.sand_red,
            canyon: canyon_w,
            // Until a landform's step says otherwise.
            part: Part::Floor,
            sand_cover: 1.0,
            shore_d: f32::INFINITY,
            feature: Feature::None,
            x: fx as f32,
            z: fz as f32,
            ..Default::default()
        };
        (Place { fx, fz, wx, wz, gx, gz, regions, blend, engine, slope_c, river, river_calm, calm, bed, shore }, raw)
    }

    /// How much of landform `lf` a blend is: the summed weight of its regions of that landform.
    fn weight_of(&self, blend: &Blend, lf: Landform) -> f32 {
        blend.iter().filter(|&(k, _)| self.biomes[k].landform == lf).map(|(_, w)| w).sum()
    }

    /// The region with the most weight among those of a landform, whose details these are.
    fn main_of(&self, regions: &Blend, lf: Landform) -> Option<usize> {
        regions
            .iter()
            .filter(|&(k, _)| self.biomes[k].landform == lf)
            .fold(None, |b: Option<(usize, f32)>, (k, w)| if b.is_none_or(|b| w > b.1) { Some((k, w)) } else { b })
            .map(|b| b.0)
    }

    /// The direction a region's wind blows toward. Sand laid by the wind (drifts, dunes) is
    /// worked out for each region with its own wind and blended by weight. Blending the
    /// winds would turn the ridges across a border instead, and far from the origin a turn
    /// of a degree moves them tens of blocks: they break up into noise.
    fn wind_of(&self, k: usize) -> (f64, f64) {
        let t = (self.biomes[k].inputs.wind_deg as f64).to_radians();
        (-t.sin(), t.cos())
    }

    /// The simulated ground at block (x, z), without detail: the floor a landform's objects
    /// stand on.
    fn floor_at(&self, x: f32, z: f32) -> f32 {
        let c = self.c;
        ground_at(&c.height, &c.shore, &c.lake_zone, c.n, x / c.cell - 0.5, z / c.cell - 0.5).0
    }

    /// A landform's object stands only where its centre is at least half that landform. Gives
    /// back that test for landform `lf`, by the centre's block position.
    fn present(&self, lf: Landform) -> impl Fn(f32, f32) -> bool + '_ {
        let c = self.c;
        move |x: f32, z: f32| c.landform_weight(lf, x, z) >= 0.5
    }

    /// Gullies: the fine erosion's cut into the ground, where the area has tiles of it (real
    /// blocks only), fading out near water. Adds it to `raw.h`.
    fn add_gullies(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, calm, .. } = place;
        let e = &place.engine;
        if let Some(tiles) = &self.tiles {
            // Ice smooths what water would gully.
            raw.h += calm * e.gullies * (1.0 - 0.6 * raw.glac) * tiles.detail_at(fx as f32, fz as f32);
        }
    }

    /// Roughness: fine noise on the ground, more of it on steep ground and hard rock, less
    /// where ice has worked, none at the water's edge. Adds it to `raw.h`.
    fn add_roughness(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, calm, slope_c, .. } = place;
        let e = &place.engine;
        let ds = e.detail_scale.max(1.0) as f64;
        let amp = calm * e.detail_amp * (0.35 + 2.5 * slope_c.min(1.5)) * (0.5 + raw.hard) * (1.0 - 0.5 * raw.glac);
        raw.h += amp * self.detail.fbm(fx / ds, fz / ds, 4);
    }

    /// Hard rock steps into cliff bands on steep ground. Beds vary in thickness and dip
    /// gently, so the bands don't trace perfect contours.
    ///
    /// Needs the roughened ground in `raw.h` and moves it toward the nearest bed's step.
    fn add_cliff_bands(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, calm, slope_c, .. } = place;
        let (e, sea, hard) = (&place.engine, self.c.sea, raw.hard);
        if hard > 0.45 && raw.h > sea + 2.0 && e.banding > 0.0 {
            let k = calm * ((hard - 0.45) / 0.55 * 0.9 * e.banding).min(1.0) * smoothstep(0.2, 0.7, slope_c);
            let step =
                e.strata.max(1.0) * (0.75 + 0.5 * (0.5 + 0.5 * self.detail.fbm(fx / 500.0 - 70.0, fz / 500.0, 2)));
            let dip = 0.03 * (fx * 0.8 + fz * 0.6) as f32 + 6.0 * self.detail.fbm(fx / 350.0, fz / 350.0 + 33.0, 2);
            let y = raw.h + dip;
            let b0 = (y / step).floor() * step;
            let yt = b0 + step * smoothstep(0.55, 1.0, (y - b0) / step);
            raw.h += (yt - y) * k;
        }
    }

    /// Sea cliffs: where the sea cuts into high ground the shore rises abruptly. The higher
    /// the land behind the coast and the harder the rock, the taller the cliff; low or soft
    /// coasts keep their beaches.
    ///
    /// Within three cells of the coast, raises the land in `raw.h` to the cliff's height and
    /// deepens the water at its foot.
    fn add_sea_cliffs(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, gx, gz, .. } = place;
        let (c, e) = (self.c, &place.engine);
        let (n, sea, coast) = (c.n, c.sea, raw.coast);
        if e.sea_cliffs > 0.0 && coast < 3.0 * c.cell {
            let rise = (bilinear(&c.coast_relief, n, gx, gz) - sea).max(0.0);
            let rock = raw.hard + 0.25 * self.detail.fbm(fx / 300.0 + 77.0, fz / 300.0, 2);
            let cliffs = smoothstep(0.3, 0.55, rock) * smoothstep(8.0, 40.0, rise) * e.sea_cliffs.min(1.0);
            if cliffs > 0.0 {
                let band = 1.0 - smoothstep(c.cell, 3.0 * c.cell, coast);
                // Coves and buttresses: nudge the shoreline in and out before raising it.
                raw.h += cliffs * band * 4.0 * self.detail.fbm(fx / 18.0 + 5.0, fz / 18.0 - 9.0, 3);
                let height = (0.3 * rise).clamp(5.0, 45.0)
                    * (0.7 + 0.6 * (0.5 + 0.5 * self.detail.fbm(fx / 160.0, fz / 160.0 + 40.0, 2)))
                    * (0.8 + 0.4 * (0.5 + 0.5 * self.detail.fbm(fx / 9.0, fz / 9.0 + 70.0, 2)))
                    * cliffs
                    * e.sea_cliffs.max(1.0);
                if raw.h > sea {
                    raw.h = raw.h.max(sea + height * band);
                } else {
                    raw.h -= 3.0 * cliffs * band; // deep water at the foot, no shallows
                }
            }
        }
    }

    /// Drifts: wind-blown sand on hot, dry, flat ground outside the sand seas, low ridges
    /// across the wind, a few blocks high and made of sand (see `finish`).
    ///
    /// Needs the ground with its cliffs in `raw.h`. Adds the ridges to it and records in
    /// `raw.drift` how much sand lies here.
    fn add_drifts(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, calm, slope_c, .. } = place;
        let (e, sea) = (&place.engine, self.c.sea);
        let t_here = raw.temp0 - e.lapse_c_per_km * (raw.h - sea) * self.s.world.meters_per_block / 1000.0;
        let dune = calm
            * e.dunes
            * smoothstep(320.0, 120.0, raw.precip)
            * smoothstep(15.0, 22.0, t_here)
            * (1.0 - smoothstep(0.12, 0.3, slope_c))
            * smoothstep(sea + 1.0, sea + 4.0, raw.h);
        if dune > 0.01 {
            let wander = 40.0 * self.detail.fbm(fx / 240.0 + 11.0, fz / 240.0 - 3.0, 2) as f64;
            let crest: f32 = place
                .blend
                .iter()
                .map(|(k, w)| {
                    let (vx, vz) = self.wind_of(k);
                    let p = ((fx * vx + fz * vz + wander) / 90.0).rem_euclid(1.0) as f32;
                    w * if p < 0.7 { smoothstep(0.0, 0.7, p) } else { 1.0 - smoothstep(0.7, 1.0, p) }
                })
                .sum();
            let size = 1.5 + 3.5 * (0.5 + 0.5 * self.detail.fbm(fx / 400.0, fz / 400.0 + 90.0, 2));
            // Drifts break up here and there along their length.
            let segment = smoothstep(-0.5, 0.15, self.detail.fbm(fx / 160.0 + 300.0, fz / 160.0, 2));
            raw.h += dune * size * crest * segment;
            raw.drift = (dune * (0.4 + crest * segment)).min(1.0);
        }
    }

    /// Canyon formations stand on the floor built so far, kept clear of rivers and lakes.
    ///
    /// With detail on, raises `raw.h` where a formation stands and says in `raw.part` which
    /// part of one the column is. The formations' rock and how green their tops are
    /// (`raw.rock`, `raw.green`) are the main canyon region's wherever there is one, formation
    /// or not.
    fn add_canyon_formations(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, calm, .. } = place;
        let c = self.c;
        if let Some(k) = self.main_of(&place.regions, Landform::Canyon) {
            let cr = &self.biomes[k].canyon;
            raw.rock = cr.rock.round().clamp(0.0, 3.0) as u8;
            raw.green = cr.green_tops;
        }
        if self.s.stages.detail && raw.canyon > 0.0 && calm > 0.3 {
            if let Some((k, field)) = self
                .main_of(&place.regions, Landform::Canyon)
                .and_then(|k| self.feats[k].canyon.as_ref().map(|f| (k, f)))
            {
                // Along rivers only, if the biome says so: within that far of one.
                let along = self.biomes[k].canyon.riverside / self.s.world.meters_per_block;
                let here = self.present(Landform::Canyon);
                let present_c = |x: f32, z: f32| here(x, z) && (along <= 0.0 || c.river_distance(x, z) <= along);
                let floor_at = |x: f32, z: f32| self.floor_at(x, z);
                let hit = field.at(fx as f32, fz as f32, raw.h, &floor_at, &present_c);
                if hit.rise > 0.0 {
                    raw.h += hit.rise;
                    raw.part = hit.part;
                }
            }
        }
    }

    /// Plateau country: the ground lifted to the plateau's height but along its rivers, which
    /// run in gorges cut down to them (and around lakes, which sit in hollows of it).
    ///
    /// Records the plateau's share here in `raw.plateau`. With detail on, raises `raw.h` by
    /// the plateau's lift (all of it from half a share up, eased in below that), and the
    /// plateau's rock and greenness take the place of a canyon's (`raw.rock`, `raw.green`).
    /// From a quarter share up, so does the part of a gorge the column is (`raw.part`).
    fn add_plateau(&self, place: &Place, raw: &mut Raw) {
        let &Place { wx, wz, gx, gz, .. } = place;
        let c = self.c;
        let plateau_w = self.weight_of(&place.blend, Landform::Plateau);
        raw.plateau = plateau_w;
        if let (true, Some(k)) =
            (self.s.stages.detail && plateau_w > 0.0, self.main_of(&place.regions, Landform::Plateau))
        {
            let pr = &self.biomes[k].plateau;
            let coast_in = bilinear(&c.coast_signed, c.n, gx, gz);
            let (rise, p) = crate::plateau::at(
                pr,
                self.s.world.meters_per_block,
                &self.detail,
                self.s.seed,
                wx,
                wz,
                c.gorge_river(wx, wz),
                coast_in,
                c.lake_distance(wx, wz),
                c.cell,
            );
            let k_w = smoothstep(0.0, 0.5, plateau_w);
            raw.h += rise * k_w;
            if k_w > 0.5 {
                raw.part = p;
            }
            raw.rock = pr.rock.round().clamp(0.0, 4.0) as u8;
            raw.green = pr.green;
        }
    }

    /// Dunes: a sea of sand to its border, fading out just past it and toward the shore.
    ///
    /// Records the sand sea's share here in `raw.dunes` and the main sand sea's sand
    /// (`raw.red`, `raw.sand_cover`). With detail on, adds the dunes to `raw.h` and records
    /// their relief (`raw.dune_rise`, `raw.dune_rel`).
    fn add_dunes(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, calm, .. } = place;
        let dunes_w = self.weight_of(&place.blend, Landform::Dunes);
        raw.dunes = dunes_w;
        if let Some((k, d)) =
            self.main_of(&place.regions, Landform::Dunes).and_then(|k| self.feats[k].dunes.as_ref().map(|d| (k, d)))
        {
            if self.s.stages.detail {
                // Each sand sea's dunes along its own wind, blended where two meet.
                let sand = place.blend.iter().filter_map(|(j, w)| {
                    self.feats[j].dunes.as_ref().map(|dj| {
                        let (vx, vz) = self.wind_of(j);
                        w * dj.at(fx as f32, fz as f32, (vx as f32, vz as f32))
                    })
                });
                raw.dune_rise = sand.sum::<f32>() / dunes_w
                    * calm
                    * smoothstep(SAND_SEA_REACH, 0.7, dunes_w)
                    * smoothstep(0.0, 1.5 * self.c.cell, raw.coast);
                raw.h += raw.dune_rise;
            }
            raw.dune_rel = d.relative(raw.dune_rise);
            raw.red = self.biomes[k].dunes.red;
            raw.sand_cover = self.biomes[k].dunes.cover;
        }
    }

    /// Savanna: granite kopjes and domes on the plain.
    ///
    /// Records the savanna's share here in `raw.savanna` and its share of bare earth in
    /// `raw.bare`. With detail on, adds the outcrops to `raw.h` and marks as rock
    /// (`raw.feature`) a column one raises by more than a block and a half.
    fn add_outcrops(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, calm, .. } = place;
        raw.savanna = self.weight_of(&place.blend, Landform::Savanna);
        if let Some(k) = self.main_of(&place.regions, Landform::Savanna) {
            raw.bare = self.biomes[k].savanna.bare;
            if let (true, Some(o)) = (self.s.stages.detail, self.feats[k].outcrops.as_ref()) {
                // Rivers and lakes wear a way through them.
                let rise = o.at(fx as f32, fz as f32, &self.present(Landform::Savanna)) * smoothstep(0.2, 0.8, calm);
                raw.h += rise;
                if rise > 1.5 {
                    raw.feature = Feature::Rock;
                }
            }
        }
    }

    /// Peatland: tussocks and hummocks, and pools (applied after rivers and lakes).
    ///
    /// Records the peatland's share here in `raw.peat` and, with detail on, adds the hummocks
    /// to `raw.h`. Gives back the bog pool at this column, for [`Ctx::fill_pool`]: none unless
    /// the main peatland has pools and the column is clear of rivers and lakes.
    fn add_peatland(&self, place: &Place, raw: &mut Raw) -> Option<Pool> {
        let &Place { fx, fz, calm, .. } = place;
        let c = self.c;
        let n = c.n;
        let peat_w = self.weight_of(&place.blend, Landform::Peatland);
        raw.peat = peat_w;
        let mut pool = None;
        if let Some(k) = self.main_of(&place.regions, Landform::Peatland) {
            if self.s.stages.detail {
                raw.h += smoothstep(0.0, 0.6, peat_w)
                    * self.biomes[k].peat.hummocks
                    * (0.5 + 0.5 * self.detail.fbm(fx / 4.0 + 77.0, fz / 4.0, 2)).clamp(0.0, 1.0);
            }
            if let (true, Some(p)) = (calm > 0.5, self.feats[k].pools.as_ref()) {
                let slope_at = |x: f32, z: f32| {
                    let (gx, gz) = (x / c.cell - 0.5, z / c.cell - 0.5);
                    (
                        bicubic(&c.height, n, gx + 1.0, gz) - bicubic(&c.height, n, gx - 1.0, gz),
                        bicubic(&c.height, n, gx, gz + 1.0) - bicubic(&c.height, n, gx, gz - 1.0),
                    )
                };
                let floor_at = |x: f32, z: f32| self.floor_at(x, z);
                pool = Some(p.at(fx as f32, fz as f32, &floor_at, &slope_at, &self.present(Landform::Peatland)));
            }
        }
        pool
    }

    /// Chalk coast: the downs end in cliffs, with beaches and stacks below.
    ///
    /// Records the chalk coast's share here in `raw.chalk`. With detail on, reshapes `raw.h`
    /// along the shore and marks the columns of a beach or a stack (`raw.feature`).
    fn add_chalk_coast(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, wx, wz, gx, gz, river_calm, .. } = place;
        let c = self.c;
        let (n, sea) = (c.n, c.sea);
        let chalk_w = self.weight_of(&place.blend, Landform::ChalkCoast);
        raw.chalk = chalk_w;
        if let (true, Some(ch)) = (
            self.s.stages.detail,
            self.main_of(&place.regions, Landform::ChalkCoast).and_then(|k| self.feats[k].chalk.as_ref()),
        ) {
            let shoreline = bilinear(&c.coast_signed, n, gx, gz);
            // The ground a cell and a half inland, straight away from the sea.
            let (nx, nz) = (
                bilinear(&c.coast_signed, n, gx + 0.5, gz) - bilinear(&c.coast_signed, n, gx - 0.5, gz),
                bilinear(&c.coast_signed, n, gx, gz + 0.5) - bilinear(&c.coast_signed, n, gx, gz - 0.5),
            );
            let len = (nx * nx + nz * nz).sqrt().max(1e-3);
            let inland = self.floor_at(wx + nx / len * 1.5 * c.cell, wz + nz / len * 1.5 * c.cell);
            let cliff = ch.at(
                fx as f32,
                fz as f32,
                raw.h,
                shoreline,
                inland,
                c.cell,
                sea,
                smoothstep(0.3, 0.7, chalk_w) * smoothstep(0.2, 0.8, river_calm),
            );
            raw.h = cliff.h;
            if cliff.feature != Feature::None {
                raw.feature = cliff.feature;
            }
        }
    }

    /// Keys: low islands of old reef rock, flat on top, on wide shallow flats that tidal
    /// channels wind across; past the flats the sea floor falls away as elsewhere.
    ///
    /// Records the keys' share here in `raw.keys`. With detail on, moves `raw.h` that far
    /// toward the keys' ground, and records the distance inland from their shore
    /// (`raw.shore_d`), how wide their beaches are (`raw.beach`) and how much of a mangrove
    /// swamp this is (`raw.swamp`).
    fn add_keys(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, gx, gz, .. } = place;
        let c = self.c;
        let (n, sea) = (c.n, c.sea);
        let keys_w = self.weight_of(&place.blend, Landform::Keys);
        raw.keys = keys_w;
        if let (true, Some(k)) = (self.s.stages.detail && keys_w > 0.0, self.main_of(&place.regions, Landform::Keys)) {
            let kr = &self.biomes[k].keys;
            let mpb = self.s.world.meters_per_block;
            // Distance inland from the shore, negative at sea: the continent's coast, made ragged,
            // and within it the keys, strung out along the wind in chains with lagoons between.
            let coast_s = bilinear(&c.coast_signed, n, gx, gz)
                + 0.6 * c.cell * self.detail.fbm(fx / 70.0 + 31.0, fz / 70.0 - 17.0, 3)
                + 4.0 * self.detail.fbm(fx / 9.0 - 3.0, fz / 9.0 + 41.0, 2);
            let (vx, vz) = self.wind_of(k);
            let (along, across) = (fx * vx + fz * vz, fz * vx - fx * vz);
            let len = (kr.chain_m / mpb).max(20.0) as f64;
            let chain = self.detail.fbm(along / len + 410.0, across / (0.25 * len) - 230.0, 3)
                + 0.25 * self.detail.fbm(fx / (0.2 * len) - 70.0, fz / (0.2 * len) + 15.0, 2);
            // Blocks from the edge of a key: the field's slope there is about 2.5 a key's width.
            let keys_s = (chain - (0.45 - 0.9 * kr.islands)) * 0.25 * len as f32 / 0.6;
            let s = coast_s.min(keys_s);
            let keys_h = if s >= 0.0 {
                // A few metres of rock, rising over the first blocks from the water.
                let top =
                    kr.island_m / mpb * (0.75 + 0.5 * (0.5 + 0.5 * self.detail.fbm(fx / 120.0, fz / 120.0 + 7.0, 2)));
                sea + 0.3 + top * smoothstep(0.0, 12.0, s)
            } else {
                let d = -s;
                let flats =
                    kr.flats_m / mpb * (0.7 + 0.6 * (0.5 + 0.5 * self.detail.fbm(fx / 45.0 - 60.0, fz / 45.0, 3)));
                let mut bed = sea - 0.3 - flats * smoothstep(0.0, 10.0, d);
                // Mangrove swamps in the lagoons (within the continent's outline): the bed just
                // under the water, mud, and mudbanks breaking the surface here and there.
                if kr.mangroves > 0.0 {
                    let lagoon = smoothstep(-0.5 * c.cell, 0.5 * c.cell, coast_s);
                    let level = 0.3 - 0.6 * kr.mangroves;
                    raw.swamp = lagoon
                        * smoothstep(level, level + 0.08, self.detail.fbm(fx / 300.0 - 510.0, fz / 300.0 + 220.0, 3));
                    if raw.swamp > 0.0 {
                        let bank = smoothstep(0.35, 0.45, self.detail.fbm(fx / 40.0 + 77.0, fz / 40.0 - 31.0, 2));
                        let mud = sea - 0.6 + 0.25 * self.detail.fbm(fx / 12.0 - 5.0, fz / 12.0 + 9.0, 2) + 0.8 * bank;
                        bed = lerp(bed, mud, raw.swamp);
                    }
                }
                // Channels along the ridges of a noise, a few blocks wide.
                if kr.channels > 0.0 {
                    let ridge = self.detail.fbm(fx / 260.0 + 140.0, fz / 260.0 - 90.0, 3).abs();
                    let width = 0.02 + 0.06 * kr.channels;
                    if ridge < width {
                        let t = 1.0 - ridge / width;
                        bed -= (2.5 + 2.0 * kr.channels) / mpb * t * t * smoothstep(4.0, 20.0, d);
                    }
                }
                let reach = kr.flats_km * 1000.0 / mpb;
                lerp(bed, raw.h.min(bed), smoothstep(reach, 1.6 * reach, d))
            };
            raw.h = lerp(raw.h, keys_h, keys_w.min(1.0));
            raw.shore_d = s;
            raw.swamp *= keys_w.min(1.0);
            raw.beach = kr.beach_m / mpb * (0.6 + 0.8 * (0.5 + 0.5 * self.detail.fbm(fx / 30.0 + 9.0, fz / 30.0, 2)));
        }
    }

    /// Lagoon: a high island (as simulated) ringed by a lagoon and a barrier reef with motus
    /// on it, the open ocean beyond.
    ///
    /// With detail on and where the lagoon is most of the blend, replaces `raw.h` off the
    /// island's shore with the lagoon's floor, the reef or its outer wall, and says in
    /// `raw.lagoon` where the bed is the lagoon's floor and where it is coral.
    fn add_lagoon(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, gx, gz, .. } = place;
        let c = self.c;
        let (n, sea) = (c.n, c.sea);
        let lagoon_w = self.weight_of(&place.blend, Landform::Lagoon);
        if let (true, Some(k)) =
            (self.s.stages.detail && lagoon_w > 0.5, self.main_of(&place.regions, Landform::Lagoon))
        {
            let lr = &self.biomes[k].lagoon;
            let mpb = self.s.world.meters_per_block;
            let s = bilinear(&c.coast_signed, n, gx, gz)
                + 0.5 * c.cell * self.detail.fbm(fx / 80.0 - 13.0, fz / 80.0 + 61.0, 3)
                + 3.0 * self.detail.fbm(fx / 10.0 + 7.0, fz / 10.0 - 2.0, 2);
            if s < 0.0 {
                let d = -s;
                // The reef's distance from the shore wanders a little along it.
                let width = lr.lagoon_km * 1000.0 / mpb
                    * (0.85 + 0.3 * (0.5 + 0.5 * self.detail.fbm(fx / 700.0 + 31.0, fz / 700.0, 2)));
                let half = 0.5 * lr.reef_m / mpb;
                let depth = lr.lagoon_m / mpb
                    * (0.75 + 0.5 * (0.5 + 0.5 * self.detail.fbm(fx / 60.0 - 40.0, fz / 60.0 + 4.0, 3)));
                if d < width - half {
                    // The lagoon: shelving from the beach, deepest in the middle, rising to the reef.
                    let shelf =
                        smoothstep(0.0, 25.0, d) * (1.0 - 0.6 * smoothstep(width - half - 60.0, width - half, d));
                    let mut bed = sea - 0.4 - depth * shelf;
                    if lr.coral_heads > 0.0
                        && self.detail.fbm(fx / 14.0 + 300.0, fz / 14.0 - 80.0, 2) > 0.6 - 0.9 * lr.coral_heads
                    {
                        bed = bed.max(sea - 1.6);
                        raw.lagoon = 2;
                    } else {
                        raw.lagoon = 1;
                    }
                    raw.h = bed;
                } else if d < width + half {
                    // The reef: a crest a metre or so under the water, motus on it, passes through.
                    let along = self.detail.fbm(fx / 260.0 - 90.0, fz / 260.0 + 15.0, 2);
                    if along > 0.7 - 0.9 * lr.passes {
                        raw.h = sea - depth.max(3.0);
                        raw.lagoon = 1;
                    } else if self.detail.fbm(fx / 140.0 + 55.0, fz / 140.0 - 70.0, 3) > 0.45 - 1.1 * lr.motus {
                        let t = 1.0 - (d - width).abs() / half;
                        raw.h = sea + 0.3 + 1.6 * smoothstep(0.0, 0.5, t);
                    } else {
                        raw.h = sea - 1.0 + 0.4 * self.detail.fbm(fx / 9.0, fz / 9.0 + 40.0, 2);
                        raw.lagoon = 2;
                    }
                } else {
                    // The reef's outer wall, falling steeply to the ocean floor.
                    raw.h = raw.h.min((sea - 4.0 - 0.6 * (d - width - half)).max(sea - 48.0));
                }
            }
        }
    }

    /// Lakes: a column under a lake's water gets the lake's bed and its level. In a desert
    /// basin the lake may have dried out to a flat salt pan instead.
    ///
    /// Works on the ground [`carve_river`] left. Lowers `raw.h` to the bed and sets the
    /// column's water (the lake's takes the place of a river's), marks ground less than two
    /// blocks above the lake's level as wet, and marks a salt pan in `raw.salt`.
    fn fill_lake(&self, place: &Place, raw: &mut Raw) {
        let &Place { gx, gz, bed, shore, .. } = place;
        let c = self.c;
        let n = c.n;
        if self.s.stages.lakes && shore.is_finite() {
            // Under a lake where the shore surface is below its water (see `ground_at`); the
            // ground there is the lake bed. The lake is the lowest one among the cells the
            // surfaces are interpolated from.
            let (ix, iz) = (gx.floor() as i64, gz.floor() as i64);
            let mut lvl = f32::NAN;
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (x, z) = ((ix + dx).clamp(0, n as i64 - 1) as usize, (iz + dz).clamp(0, n as i64 - 1) as usize);
                let l = c.lake[z * n + x];
                if l.is_finite() && !(lvl >= l) {
                    lvl = l;
                }
            }
            if lvl.is_finite() {
                let level = lvl.floor();
                if shore < level {
                    raw.h = raw.h.min(bed);
                    if raw.h < level {
                        raw.water = level;
                        raw.kind = WaterKind::Lake;
                    }
                }
                raw.wet |= raw.h < level + 2.0;
                // In a desert basin a lake may have dried out to a flat salt pan.
                let salt = self.biomes[place.regions.main()].water.salt_flats;
                if salt > 0.0
                    && raw.kind == WaterKind::Lake
                    && hash01(level as i32, (lvl * 16.0) as i32, self.s.seed ^ 0x5A17) < salt
                {
                    raw.h = level - 0.25;
                    raw.water = f32::NAN;
                    raw.kind = WaterKind::None;
                    raw.salt = true;
                    raw.wet = false;
                }
            }
        }
    }

    /// Bog pools: `pool` is the one [`Ctx::add_peatland`] found at this column, if any. It
    /// counts only where no river or lake has left water.
    ///
    /// Under a pool that lies above the sea, lowers `raw.h` to its bed and sets the column's
    /// water. On a pool's shore, eases `raw.h` to the water's level, marks the shore's first
    /// blocks as the pool's rim (`raw.feature`) and the nearer ground as wet.
    fn fill_pool(&self, pool: Option<Pool>, raw: &mut Raw) {
        let sea = self.c.sea;
        if let Some(p) = pool.filter(|_| !raw.water.is_finite()) {
            if let Some(level) = p.level.filter(|l| *l > sea) {
                raw.h = raw.h.min(level - p.depth);
                raw.water = level;
                raw.kind = WaterKind::Lake;
                raw.wet = true;
            } else if let Some(shore) = p.shore {
                raw.h = lerp(raw.h, shore, p.pull);
                if p.rim {
                    raw.feature = Feature::PoolRim;
                }
                raw.wet |= p.pull > 0.3;
            }
        }
    }

    /// Glaciers: ice filling the valley to a smooth surface, over the ground and any river.
    /// Its edge wanders in and out across the cells, in lobes and smaller notches.
    ///
    /// Where the ice stands clear of the ground, raises `raw.h` to its surface, records its
    /// thickness in `raw.ice` and takes away the water under it.
    fn add_glacier(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, wx, wz, .. } = place;
        let ragged = 7.0 * self.detail.fbm(fx / 48.0 + 120.0, fz / 48.0 - 45.0, 3)
            + 2.5 * self.detail.fbm(fx / 11.0 - 7.0, fz / 11.0 + 31.0, 2);
        if let Some((s, _)) =
            self.c.ice_at(wx, wz).filter(|(s, t)| *t + ragged / self.s.world.meters_per_block > 0.0 && *s > raw.h + 0.8)
        {
            raw.ice = s - raw.h;
            raw.h = s;
            raw.water = f32::NAN;
            raw.kind = WaterKind::None;
        }
    }

    /// The sea: a column still without water whose ground is below sea level is under it. In
    /// a biome with icebergs, one may float here in place of the water.
    ///
    /// Sets the column's water to the sea's, or raises `raw.h` to an iceberg's top and
    /// records its thickness in `raw.ice`.
    fn fill_sea(&self, place: &Place, raw: &mut Raw) {
        let &Place { fx, fz, .. } = place;
        let sea = self.c.sea;
        if !raw.water.is_finite() && raw.h < sea {
            raw.water = sea;
            raw.kind = WaterKind::Ocean;
            // Icebergs, in deep enough water.
            let bergs = self.biomes[place.regions.main()].water.icebergs;
            if bergs > 0.0 && raw.h < sea - 3.0 {
                if let Some(top) = iceberg(fx as f32, fz as f32, sea, bergs, self.s.seed) {
                    raw.ice = top - raw.h;
                    raw.h = top;
                    raw.water = f32::NAN;
                    raw.kind = WaterKind::None;
                }
            }
        }
    }
}

/// Rivers only ever cut into the ground: a channel below the water, and banks eased down
/// toward it. Where the ground is already lower they leave it alone.
///
/// `river` is the nearest river to the column (`Place::river`). In its channel, lowers `raw.h`
/// to the bed and sets the column's water; on its banks, eases `raw.h` down toward the water.
/// Either way records the river's level, whether it is a big river, where on the bank the
/// column is, whether its ground is wet, and how far the cut raised it (`raw.lifted`).
fn carve_river(river: Option<RiverHit>, raw: &mut Raw) {
    if let Some(hit) = river.filter(|r| r.d < 0.5 * r.width + r.bank) {
        let ground = raw.h;
        let half = 0.5 * hit.width;
        let level = hit.surface.floor();
        if hit.d < half {
            let t = hit.d / half;
            raw.h = ground.min(hit.surface - hit.depth * (1.0 - t * t));
            raw.water = level;
            raw.kind = WaterKind::River;
            raw.bank = 1.0;
        } else {
            let t = (hit.d - half) / hit.bank;
            raw.h = ground.min(lerp(hit.surface + 0.6, ground, smoothstep(0.0, 1.0, t)));
            raw.bank = 1.0 - t;
        }
        raw.river_level = level;
        raw.big_river = hit.width > 5.0;
        raw.wet = hit.d < half + 0.5 * hit.bank;
        raw.lifted = (raw.h - ground).max(0.0);
    }
}

/// The top of an iceberg at block (x, z), if one floats there: bergs on a jittered grid,
/// `share` of its cells holding one, 4 to 16 blocks across their waterline and standing up to
/// about as high, lumpy and leaning.
fn iceberg(x: f32, z: f32, sea: f32, share: f32, seed: u32) -> Option<f32> {
    const G: f32 = 56.0;
    let (ci, cj) = ((x / G).floor() as i32, (z / G).floor() as i32);
    let mut best: Option<f32> = None;
    for j in cj - 1..=cj + 1 {
        for i in ci - 1..=ci + 1 {
            let u = |k: i32| hash01(i * 5 + k, j * 7 - k, seed ^ 0x1CEB);
            if u(0) >= 0.4 * share {
                continue;
            }
            let (cx, cz) = ((i as f32 + 0.2 + 0.6 * u(1)) * G, (j as f32 + 0.2 + 0.6 * u(2)) * G);
            let r = 4.0 + 12.0 * u(3) * u(3);
            let (dx, dz) = (x - cx, z - cz);
            let a = libm::atan2f(dz, dx);
            let d = (dx * dx + dz * dz).sqrt()
                * (1.0 + 0.22 * libm::sinf(3.0 * a + 6.0 * u(4)) + 0.1 * libm::sinf(5.0 * a + 6.0 * u(5)));
            if d >= r {
                continue;
            }
            let hb = 1.5 + 0.9 * r * (0.3 + 0.7 * u(6));
            let lean = 0.35 * (dx * libm::cosf(6.0 * u(7)) + dz * libm::sinf(6.0 * u(7))) / r;
            let top = sea + hb * (1.0 - (d / r).powi(2)).max(0.0).sqrt() * (1.0 + lean).max(0.3);
            if best.is_none_or(|b| top > b) {
                best = Some(top);
            }
        }
    }
    best.filter(|t| *t > sea + 0.5)
}

/// Generates the `w` × `h` columns starting at block (x0, z0).
pub fn generate_area(c: &Continent, s: &Settings, x0: i32, z0: i32, w: usize, h: usize) -> Area {
    generate_area_strided(c, s, x0, z0, w, h, 1)
}

/// Level-of-detail version of [`generate_area`]: the same column function, sampled once per
/// `stride` × `stride` patch (at its centre). Used for distant terrain, like Distant Horizons.
pub fn generate_area_strided(c: &Continent, s: &Settings, x0: i32, z0: i32, w: usize, h: usize, stride: i32) -> Area {
    let t0 = std::time::Instant::now();
    let stride = stride.max(1);
    let mut ctx = Ctx::new(c, s);
    if stride == 1 && s.stages.detail && ctx.biomes.iter().any(|b| b.engine.gullies > 0.0) {
        let (x1, z1) = (x0 + w as i32 + 1, z0 + h as i32 + 1);
        ctx.tiles = Some(tiles_for(c, s, &ctx.warp, x0 - 1, z0 - 1, x1, z1));
    }
    let ctx = ctx;
    // One sample of margin on every side so slopes and banks see their neighbours.
    let mw = w + 2;
    let mut raw = vec![Raw::default(); mw * (h + 2)];
    raw.par_chunks_mut(mw).enumerate().for_each(|(j, row)| {
        for (i, r) in row.iter_mut().enumerate() {
            let x = x0 + (i as i32 - 1) * stride + stride / 2;
            let z = z0 + (j as i32 - 1) * stride + stride / 2;
            *r = ctx.sample(x, z);
        }
    });

    let n = w * h;
    let mut top = vec![0.0f32; n];
    let mut water = vec![f32::NAN; n];
    let mut mat = vec![0u8; n];
    let mut soil = vec![0u8; n];
    let mut climate = vec![0u8; 2 * n];
    let mut above_snowline = vec![false; n];
    top.par_chunks_mut(w)
        .zip(water.par_chunks_mut(w))
        .zip(mat.par_chunks_mut(w))
        .zip(soil.par_chunks_mut(w))
        .zip(climate.par_chunks_mut(2 * w))
        .zip(above_snowline.par_chunks_mut(w))
        .enumerate()
        .for_each(|(j, (((((t, wa), m), so), cl), sn))| {
            for i in 0..w {
                let col = finish(&ctx, &raw, mw, i + 1, j + 1, stride as f32);
                t[i] = col.top;
                wa[i] = col.water;
                m[i] = col.mat as u8;
                so[i] = col.soil;
                cl[2 * i] = (col.temp_c + 64.0).round().clamp(0.0, 255.0) as u8;
                cl[2 * i + 1] = (col.precip / 16.0).round().clamp(0.0, 255.0) as u8;
                sn[i] = col.above_snowline;
            }
        });
    let (mut held, mut lifted) = (0usize, 0usize);
    let mut held_mask = vec![0u8; n];
    for j in 0..h {
        for i in 0..w {
            let r = &raw[(j + 1) * mw + i + 1];
            lifted += (r.lifted >= 1.0) as usize;
            let k = j * w + i;
            if !water[k].is_finite() && top[k] - r.h >= 1.0 {
                held += 1;
                held_mask[k] = (top[k] - r.h).round().clamp(1.0, 255.0) as u8;
            }
        }
    }

    let wet = water.iter().filter(|v| v.is_finite()).count();
    let partial = top.iter().zip(&water).filter(|(t, w)| !w.is_finite() && t.fract() != 0.0).count();
    let (mut slope_sum, mut slope_n) = (0.0f64, 0usize);
    for z in 2..h.saturating_sub(2) {
        for x in 2..w.saturating_sub(2) {
            let i = z * w + x;
            if !water[i].is_finite() {
                let gx = (top[i + 2] - top[i - 2]) / (4 * stride) as f32;
                let gz = (top[i + 2 * w] - top[i - 2 * w]) / (4 * stride) as f32;
                slope_sum += libm::atanf((gx * gx + gz * gz).sqrt()).to_degrees() as f64;
                slope_n += 1;
            }
        }
    }
    let stats = AreaStats {
        ms: t0.elapsed().as_secs_f64() * 1000.0,
        min_y: top.iter().copied().fold(f32::MAX, f32::min),
        max_y: top.iter().copied().fold(f32::MIN, f32::max),
        water_fraction: wet as f32 / n.max(1) as f32,
        partial_fraction: partial as f32 / (n - wet).max(1) as f32,
        mean_slope_deg: (slope_sum / slope_n.max(1) as f64) as f32,
        held_fraction: held as f32 / (n - wet).max(1) as f32,
        lifted_fraction: lifted as f32 / n.max(1) as f32,
    };
    Area { x0, z0, w, h, stride, top, water, mat, soil, climate, above_snowline, held: held_mask, stats }
}

/// One finished column, as an [`Area`] keeps it.
struct Column {
    top: f32,
    water: f32,
    mat: Material,
    soil: u8,
    temp_c: f32,
    precip: f32,
    above_snowline: bool,
}

/// A dry column as the surface rules read it: its slope and climate, plain and dithered, and
/// what its ground is part of.
struct Ground<'a> {
    /// The column by itself.
    r: &'a Raw,
    /// Its slope (degrees) and the temperature at its height (°C).
    angle: f32,
    temp_c: f32,
    /// Broad patches and fine speckle, and the two mixed into the dither the rules' thresholds
    /// are shifted by.
    patch: f32,
    speck: f32,
    jitter: f32,
    /// The temperature, the slope and the rainfall, dithered.
    t_d: f32,
    a_d: f32,
    p_d: f32,
    /// The slope past which the ground is bare (degrees).
    bare: f32,
    /// Whether this is canyon country, a canyon's or a plateau's.
    canyon: bool,
    /// The formations' rock, and whether it is the red sandstone.
    formation_rock: Material,
    red: bool,
    /// Which part of a formation the column is (a plateau's gentle green talus counts as
    /// floor).
    part: Part,
}

impl<'a> Ground<'a> {
    /// Reads dry column `r` for the surface rules. `angle` is its slope (degrees), `temp_c`
    /// the temperature at its height, `patch` and `speck` the noise there.
    fn of(r: &'a Raw, angle: f32, temp_c: f32, patch: f32, speck: f32) -> Self {
        let p = r.precip;
        let jitter = 0.65 * patch + 0.35 * speck;
        let t_d = temp_c + 1.8 * jitter;
        let a_d = angle + 7.0 * jitter;
        let p_d = p * (1.0 + 0.25 * jitter);

        // Soft rock and wet climates keep soil and vegetation on steeper ground (green tropical
        // cliffs); ice-scoured ground is barer.
        let bare = r.bare_slope + (1.0 - r.hard) * 8.0 + 16.0 * smoothstep(1200.0, 3000.0, p) - r.glac * 4.0;
        // Canyon country: caprock on the formations, coloured beds on their cliffs and steep
        // talus, red sand on gentle talus and on the floor.
        let canyon = r.canyon + r.plateau + 0.45 * jitter > 0.5;
        // Formations' rock, if not the red sandstone (whose floor is a red desert's).
        let formation_rock = match r.rock {
            1 => Material::Dolomite,
            2 => Material::Limestone,
            3 => Material::Basalt,
            4 => Material::Sandstone,
            _ => Material::Caprock,
        };
        // A plateau's ledges and talus carry soil and plants where they are gentle enough and
        // green enough: then they are ground like any other.
        let part =
            if r.plateau > 0.5 && r.part == Part::Talus && a_d < 28.0 + 12.0 * r.green && 0.5 + 0.5 * speck < r.green {
                Part::Floor
            } else {
                r.part
            };
        let red = r.rock == 0;
        Ground { r, angle, temp_c, patch, speck, jitter, t_d, a_d, p_d, bare, canyon, formation_rock, red, part }
    }

    /// Exposed rock: mostly stone, with patches of andesite and tuff; basalt on volcanoes.
    fn rock(&self) -> Material {
        if self.r.volc > 0.3 {
            Material::Basalt
        } else if self.patch > 0.3 {
            Material::Andesite
        } else if self.patch < -0.35 {
            Material::Tuff
        } else {
            Material::Stone
        }
    }

    /// Whether the column counts as ground of a landform it has share `w` of: more than half,
    /// the line dithered.
    fn landform(&self, w: f32) -> bool {
        w + 0.45 * self.jitter > 0.5
    }
}

/// Finishes the column at (`i`, `j`) of the grid of raw columns (`mw` across, `stride` blocks
/// apart), now that its four neighbours are known: its slope, its surface material and the
/// soil under it, and the height of its top, which is never below a neighbour's water.
fn finish(ctx: &Ctx, raw: &[Raw], mw: usize, i: usize, j: usize, stride: f32) -> Column {
    let (s, c) = (ctx.s, ctx.c);
    let r = &raw[j * mw + i];
    let west = &raw[j * mw + i - 1];
    let east = &raw[j * mw + i + 1];
    let north = &raw[(j - 1) * mw + i];
    let south = &raw[(j + 1) * mw + i];
    let slope = 0.5 * ((east.h - west.h).powi(2) + (south.h - north.h).powi(2)).sqrt() / stride;
    let angle = libm::atanf(slope).to_degrees();
    let mpb = s.world.meters_per_block;
    let temp_c = r.temp0 - r.lapse * (r.h - c.sea) * mpb / 1000.0;
    let p = r.precip;

    // Broad patches and fine speckle. Thresholds are dithered with them so boundaries wander
    // across the ground instead of tracing contour lines.
    let patch = ctx.detail.fbm(r.x as f64 / 70.0 + 500.0, r.z as f64 / 70.0, 2);
    let speck = ctx.detail.fbm(r.x as f64 / 7.0 - 200.0, r.z as f64 / 7.0, 2);

    // A column that holds water is its bed, in whole blocks.
    if let Some(level) = r.water_level() {
        let bed = r.h.floor();
        let mat = bed_material(r, level, bed, temp_c, speck);
        return Column { top: bed, water: level, mat, soil: 2, temp_c, precip: p, above_snowline: false };
    }
    let g = Ground::of(r, angle, temp_c, patch, speck);
    let mat = ground_material(ctx, &g);
    let soil = soil_under(&g, mat);

    // Partial layers on gentle soil slopes; whole blocks everywhere else.
    let smooth = s.stages.partial_blocks && mat.is_soil() && slope < r.smoothness;
    let mut top = if smooth { (r.h * 8.0).round() / 8.0 } else { r.h.round() };
    // Containment: never sit below a neighbouring water surface, or the water would spill.
    for nb in [west, east, north, south] {
        if let Some(l) = nb.water_level() {
            top = top.max(l);
        }
    }
    Column { top, water: f32::NAN, mat, soil, temp_c, precip: p, above_snowline: temp_c < r.snowline }
}

/// What the bed under column `r`'s water is made of. `level` is the water's surface and `bed`
/// the bed's top; `temp_c` is the temperature there and `speck` the fine speckle.
fn bed_material(r: &Raw, level: f32, bed: f32, temp_c: f32, speck: f32) -> Material {
    match r.kind {
        WaterKind::Ocean if r.swamp > 0.5 => Material::Mud,
        WaterKind::Ocean if r.lagoon == 2 => Material::Coral,
        WaterKind::Ocean if r.lagoon == 1 => Material::Sand,
        WaterKind::Ocean if r.volc > 0.25 => Material::Basalt,
        WaterKind::Ocean if level - bed <= 4.0 => Material::Sand,
        WaterKind::Lake if level - bed >= 4.0 => Material::Mud,
        WaterKind::Lake if r.wet && r.water_table > 0.6 => Material::Mud,
        // Big lowland rivers run over sand; mountain streams and cold rivers over gravel.
        WaterKind::River if r.big_river && temp_c > 4.0 && speck < 0.25 => Material::Sand,
        _ => Material::Gravel,
    }
}

/// What the surface of dry ground is made of. The rules are tried in order and the first that
/// fits decides: those that come before snow ([`material_before_snow`]), then snow, then
/// those for ground below the snowline ([`material_below_snowline`]).
fn ground_material(ctx: &Ctx, g: &Ground) -> Material {
    if let Some(mat) = material_before_snow(ctx, g) {
        mat
    } else if g.t_d < g.r.snowline {
        // Snow lies on all but the steepest faces.
        if g.a_d > 50.0 {
            g.rock()
        } else {
            Material::Snow
        }
    } else {
        material_below_snowline(ctx, g)
    }
}

/// The surface rules tried before snow, in order: a glacier or an iceberg, a salt pan, a
/// formation, an outcrop, a stack or a beach, then the ground of chalk downs, a sand sea, a
/// bog, savanna and a red canyon's talus. Chalk downs, bog and savanna take the ground only
/// below the snowline; the others show through snow. Gives back the material of the first
/// rule that fits, or `None` if none does.
fn material_before_snow(ctx: &Ctx, g: &Ground) -> Option<Material> {
    let c = ctx.c;
    let &Ground { r, angle, patch, speck, t_d, a_d, bare, canyon, formation_rock, red, part, .. } = g;
    // Green tops hold their soil up steeper slopes the greener they are (karst towers under forest).
    let mat = if r.ice > 0.3 {
        // A glacier's (or iceberg's): moraine gravel at its edge, snow above the line where it
        // gathers more snow than melts (see `glacier`), bare ice below that.
        if r.ice < 1.5 && r.h > c.sea + 1.0 {
            Material::Gravel
        } else if t_d < r.snowline + crate::glacier::ELA_ABOVE_SNOWLINE_C {
            Material::Snow
        } else {
            Material::Ice
        }
    } else if r.salt {
        Material::Salt
    } else if part == Part::Rock && !red && angle < 35.0 + 25.0 * r.green && 0.5 + 0.5 * patch < r.green {
        Material::Grass // a green top
    } else if part == Part::Rock {
        formation_rock
    } else if canyon && !red && part == Part::Talus && a_d > 30.0 {
        formation_rock
    } else if canyon && !red && part == Part::Talus && a_d > 20.0 {
        Material::Gravel // scree
    } else if r.feature == Feature::Rock && g.landform(r.chalk) {
        if angle < 25.0 {
            Material::Downs
        } else {
            Material::Chalk
        } // a sea stack
    } else if r.feature == Feature::Rock {
        Material::Granite
    } else if r.feature == Feature::Beach {
        if speck > 0.35 {
            Material::Sand
        } else {
            Material::Gravel
        } // shingle, some sand
    } else if g.landform(r.chalk) && t_d >= r.snowline {
        if a_d > bare {
            Material::Chalk
        } else {
            Material::Downs
        }
    } else if g.landform(r.dunes) && a_d < 40.0 {
        // Gravel floors where the sand runs thin. Sand is one colour, except that in between
        // red and pale the pale sand collects in the hollows.
        if r.sand_cover < 0.99 && r.dune_rise < 0.4 && patch > 0.2 {
            Material::Gravel
        } else if r.red > 0.15 && r.red > 0.5 + 0.5 * (0.15 - r.dune_rel.min(1.0)) {
            Material::RedSand
        } else {
            Material::Sand
        }
    } else if g.landform(r.peat) && t_d >= r.snowline {
        if (r.feature == Feature::PoolRim && speck > 0.35) || (r.wet && speck > 0.75) {
            Material::Mud
        } else if patch > 0.25 {
            // Warm marshes (the Everglades, Las Marismas) are grass and sedge, not heather moor.
            if t_d > 14.0 {
                Material::Grass
            } else {
                Material::Moor
            }
        } else if speck > 0.6 {
            Material::Grass
        } else {
            Material::Marsh
        }
    } else if g.landform(r.savanna) && t_d >= r.snowline && a_d <= bare {
        if 0.5 + 0.5 * patch < r.bare {
            if speck > 0.5 {
                Material::RedSand
            } else {
                Material::CoarseDirt
            }
        } else {
            Material::Grass
        }
    } else if canyon && red && part == Part::Talus {
        if a_d > 30.0 {
            Material::Strata
        } else if speck > 0.5 {
            Material::CoarseDirt
        } else {
            Material::RedSand
        }
    } else {
        return None;
    };
    Some(mat)
}

/// The surface rules for ground below the snowline that no earlier rule fitted, in order:
/// blown sand, a red canyon's floor, the keys, a plateau's walls, bare rock, shores and river
/// bars, scree and outcrops, then soil by how dry, wet or cold the ground is, down to grass.
fn material_below_snowline(ctx: &Ctx, g: &Ground) -> Material {
    let c = ctx.c;
    let &Ground { r, angle, temp_c, patch, speck, jitter, t_d, a_d, p_d, bare, formation_rock, red, .. } = g;
    if r.drift > 0.45 + 0.3 * jitter && a_d < 32.0 {
        Material::Sand // a drift of blown sand
    } else if r.canyon + 0.45 * jitter > 0.5 && red && p_d < 600.0 {
        if a_d > bare - 4.0 {
            Material::Strata
        } else if patch > 0.55 && speck > -0.2 {
            Material::CoarseDirt // desert pavement
        } else {
            Material::RedSand
        }
    } else if g.landform(r.keys) && r.swamp > 0.5 {
        Material::Mud // a mudbank in a mangrove swamp
    } else if g.landform(r.keys) && r.shore_d < r.beach {
        Material::Sand // the keys' narrow beaches
    } else if g.landform(r.keys) && a_d <= bare {
        // Thin soil over reef rock: scrub, hammock and pine rockland.
        if patch > 0.45 {
            Material::CoarseDirt
        } else {
            Material::Grass
        }
    } else if g.landform(r.plateau) && a_d > bare {
        // Plateau country is made of its walls' rock, wherever it is steep (the ribs and lips of
        // its gorges' walls stand out of them; bare grey stone there striped them).
        formation_rock
    } else if a_d > bare {
        g.rock()
    } else if r.coast < c.cell * 1.5 && r.h <= c.sea + 2.5 && angle < 20.0 {
        if r.volc > 0.25 {
            Material::Basalt
        } else if temp_c < 4.0 || speck > 0.55 {
            Material::Gravel
        } else {
            Material::Sand
        }
    } else if r.bank > 0.82
        && r.h < r.river_level + 1.2
        && ctx.detail.fbm(r.x as f64 / 16.0 + 900.0, r.z as f64 / 16.0, 2) > 0.1
    {
        // Bars of sand or gravel at the water's edge, here and there; grass beyond.
        if r.big_river && temp_c > 4.0 && patch < 0.2 {
            Material::Sand
        } else {
            Material::Gravel
        }
    } else if a_d > bare - 10.0 && r.hard > 0.5 && speck > 0.15 {
        Material::Gravel // scree below rock faces
    } else if a_d > bare - 16.0 && patch > 0.45 {
        g.rock() // outcrops showing through thin soil
    } else if p_d < 300.0 {
        // Sand seas are a hot-desert thing; cold deserts are gravel and coarse soil.
        if patch > 0.35 && angle < 10.0 {
            Material::Gravel // desert pavement on the flats
        } else if t_d > 20.0 && 0.5 + 0.5 * patch < r.sand_red {
            Material::RedSand
        } else if t_d > 13.0 {
            Material::Sand
        } else {
            Material::CoarseDirt
        }
    } else if p_d < 550.0 {
        if patch < -0.3 {
            Material::Grass
        } else {
            Material::CoarseDirt
        }
    } else if r.wet && r.water_table > 0.55 && angle < 8.0 {
        if temp_c > 5.0 {
            Material::Marsh
        } else {
            Material::Mud
        }
    } else if t_d < r.snowline + r.alpine && p_d > 800.0 {
        if speck > 0.45 {
            Material::Grass
        } else {
            Material::Moor
        }
    } else if patch > 0.62 && p_d < 700.0 {
        Material::CoarseDirt // thin, dry soil
    } else if patch < -0.5 && r.water_table > 0.45 && angle < 12.0 {
        Material::Marsh // mossy hollows
    } else {
        Material::Grass
    }
}

/// How many blocks of soil-type material lie under a dry column's surface block before stone
/// (`Area::soil`), given the material of its surface.
fn soil_under(g: &Ground, mat: Material) -> u8 {
    let &Ground { r, angle, bare, .. } = g;
    let blocks = match mat {
        Material::Grass | Material::Moor | Material::Marsh | Material::CoarseDirt => {
            (r.soil_depth * (1.0 - 0.7 * smoothstep(20.0, bare, angle))).round().max(1.0)
        }
        Material::Caprock => 2.0,
        Material::Downs => 1.0,
        Material::Strata | Material::Chalk | Material::Granite => 0.0,
        Material::Sand | Material::RedSand => 4.0,
        Material::Gravel | Material::Mud => 2.0,
        // Snow on a glacier lies on its ice.
        Material::Snow if r.ice > 0.3 => r.ice.round().clamp(1.0, 250.0),
        Material::Snow => 1.0,
        Material::Stone | Material::Basalt | Material::Andesite | Material::Tuff => 0.0,
        Material::Dolomite | Material::Limestone | Material::Sandstone => 0.0,
        // A crust over sand.
        Material::Salt => 3.0,
        Material::Coral => 1.0,
        Material::Ice => r.ice.round().clamp(1.0, 250.0),
    };
    blocks as u8
}
