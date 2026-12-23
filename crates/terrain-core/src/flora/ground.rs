//! Ground plants: grass, ferns, flowers, leaf litter, heather, lily pads. Like trees, each
//! plant is a recipe (`plants/plants.json`): its block and its habitat (how much light,
//! moisture and warmth it wants, and which soils). Each biome lists its plants with shares.
//!
//! Per column the habitat is read off the ground: light from the foliage of the trees above
//! it, moisture from rain, the water table, nearby water, the soil and the slope, warmth from
//! the climate. A plant is picked by share times how well it suits the spot, in patches, and
//! how much ground is covered at all follows the biome's plant cover.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{PlacedTree, Voxel};
use crate::area::{sand_sea, Area, Material, MATERIAL_NAMES};
use crate::continent::Continent;
use crate::noise::{hash, hash01, smoothstep, Simplex};
use crate::params::{params, Biome, ParamSpec, Settings};

params! {
    /// How a biome's ground is covered.
    pub struct GroundRules in "ground" {
        cover: "Plant cover", "Ground", [0.0, 1.0, 0.01], 0.0, "frac",
            "Share of the ground with a plant on it where its plants grow well. Rock, scree, snow and bare sand stay bare";
        patchiness: "Patchiness", "Ground", [0.0, 1.0, 0.01], 0.5, "frac",
            "How much each plant gathers in patches of its own (bracken, heather) rather than mixing evenly";
        patch_m: "Patch size", "Ground", [2.0, 80.0, 1.0], 12.0, "m",
            "Typical size of those patches";
    }
}

/// How a plant stands in the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlantForm {
    /// One block.
    #[default]
    Single,
    /// Two blocks tall (`half` lower and upper).
    Double,
    /// A flat cover of 1–4 pieces with a facing (leaf litter, flower beds).
    Segments,
    /// On still water (lily pads).
    Floating,
    /// Two blocks tall, on wet ground or rooted under one block of still water and standing
    /// out of it (reeds).
    Emergent,
    /// A stack of its block, `height` blocks tall, maybe with `top` on it (cacti and their
    /// flowers).
    Column,
    /// On the bed under water, a block of it (seagrass, whose block holds its own water).
    Submerged,
    /// Two blocks tall on the bed under water, both in it (tall seagrass).
    #[serde(rename = "submerged_tall")]
    SubmergedTall,
    /// A stack of its block standing up from the sea bed under three blocks or more of the sea,
    /// `height` blocks tall at most (shorter in shallower water, its top a block under the
    /// surface), with `top` on it (kelp).
    Kelp,
}

/// A ground plant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plant {
    /// Its id, which biomes' plant lists name it by.
    pub id: String,
    /// What people call it.
    pub name: String,
    /// Its Minecraft block, e.g. "minecraft:fern" or "terraintool:heather".
    pub block: String,
    /// For one of the mod's: the vanilla block growing in its place in worlds of vanilla blocks
    /// (terrain `vanilla`), e.g. "minecraft:bush" for heather (see `mc_export::blocks::vanilla_plant`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub vanilla: String,
    /// Properties its block is placed with, and its top's (a sweet berry bush ripe, age 3;
    /// kelp grown out, age 25, so it doesn't grow on out of the sea).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, String>,
    /// Properties the block on its top (`top`) is placed with.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub top_props: BTreeMap<String, String>,
    /// How it stands in the world: one block, two, a stack, floating, under water and so on.
    pub form: PlantForm,
    /// For segments: the block property counting the pieces.
    pub amount_property: String,
    /// The light it grows in, from 0 (deep shade) to 1 (open sky).
    pub light: [f32; 2],
    /// The moisture it grows in, from 0 (desert) to 1 (bog).
    pub moisture: [f32; 2],
    /// Mean temperatures it grows between.
    pub cold_c: f32,
    /// The mean temperature (°C) above which it doesn't grow, thinning over the 2.5 below it.
    pub warm_c: f32,
    /// Materials it grows on (`MATERIAL_NAMES`).
    pub soils: Vec<String>,
    /// Only under this kind of canopy ("broadleaf" or "conifer"), if set: leaf litter.
    pub under: String,
    /// Only within this many blocks of water, if set: reeds stand at the water's edge.
    pub near_water: u32,
    /// Columns: how many blocks tall, at least and at most.
    pub height: [u8; 2],
    /// Columns: a block on top (a flower), and how often.
    pub top: String,
    /// The share of its columns that carry that top block, 0 to 1.
    pub top_chance: f32,
    /// Never next to another plant that keeps apart (cacti break against each other): only
    /// one spot in each 3×3 cell of the world can hold one, two blocks clear of the next.
    pub apart: bool,
    /// Only in clumps, if set: [spacing, radius] in blocks. Half the cells of a grid that
    /// many blocks wide hold one clump, that wide across, on ground that suits it, the other
    /// plants kept a block clear round it so it can be seen (sweet berry bushes, which prick
    /// whatever walks through them, as vanilla's taiga has them) rather than a share of the
    /// cover everywhere.
    #[serde(skip_serializing_if = "no_clumps")]
    pub clumps: [f32; 2],
}

fn no_clumps(c: &[f32; 2]) -> bool {
    c[0] <= 0.0
}

impl Default for Plant {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            block: String::new(),
            vanilla: String::new(),
            props: BTreeMap::new(),
            top_props: BTreeMap::new(),
            form: PlantForm::Single,
            amount_property: String::new(),
            light: [0.0, 1.0],
            moisture: [0.0, 1.0],
            cold_c: -50.0,
            warm_c: 50.0,
            soils: Vec::new(),
            under: String::new(),
            near_water: 0,
            height: [1, 1],
            top: String::new(),
            top_chance: 0.0,
            apart: false,
            clumps: [0.0, 0.0],
        }
    }
}

/// A plant in a biome, and its share of the ground cover.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlantChoice {
    /// The plant's id (`Plant::id`). One that names no built-in plant is passed over.
    pub plant: String,
    /// How often it is picked against the biome's other plants, before how well each suits
    /// the spot is weighed in. Shares need not add up to 1; 0 or less leaves it out.
    pub share: f32,
    /// Grows whatever the climate (a plant a player chose for a continent it isn't native to,
    /// such as carrots on the tundra): its warmth and moisture aren't asked, and any soft ground
    /// will do, as long as it has light.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hardy: bool,
}

impl Default for PlantChoice {
    fn default() -> Self {
        Self { plant: String::new(), share: 1.0, hardy: false }
    }
}

/// The soft ground a hardy plant grows on: earth, turf, sand and gravel, not rock, snow or ice.
const HARDY_SOILS: [&str; 9] = ["grass", "moor", "downs", "coarse_dirt", "sand", "red_sand", "gravel", "marsh", "mud"];

/// The built-in plants (`plants/plants.json` at the repository root), in a fixed order:
/// [`GroundPlant::plant`] indexes it.
pub fn builtin_plants() -> &'static [Plant] {
    static ALL: OnceLock<Vec<Plant>> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../plants/plants.json")).expect("plants/plants.json")
    })
}

/// The plant on one column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundPlant {
    /// Index into [`builtin_plants`].
    pub plant: u16,
    /// Pieces, 1–4, for segmented plants; blocks tall, for columns.
    pub amount: u8,
    /// 0–3: north, east, south, west. For columns, 1 if it has its top.
    pub facing: u8,
}

/// Columns this close to an area's edge may miss water just outside it (moisture), so
/// generate areas this much wider than the part that matters; and trees from at least as
/// wide an area as the plants, a tree's reach wider, for their shade.
pub const GROUND_MARGIN: i32 = 12;
/// How far nearby water moistens the ground, in blocks.
const WET_REACH: u32 = 10;

/// How many of a biome's plants are weighed at each spot: the first this many of its list.
const LIST_MAX: usize = 64;
/// The same where every plant in the list is one of the first [`SHORT_LIST_PLANTS`]: the rest of
/// a longer list grows nothing. Worlds were made so, and stay so.
const SHORT_LIST_MAX: usize = 32;
/// The built-in plants up to kelp, the ones there were when lists were cut at
/// [`SHORT_LIST_MAX`]. No world from then names a later one, so naming one marks a longer list.
const SHORT_LIST_PLANTS: usize = 72;

/// How far a column's middle is from the clump of its cell of the clump grid (cells `every`
/// blocks wide; half hold one, kept clear of the cell's edges by its radius and a block), or
/// None when its cell has none.
fn clump_distance(wx: i32, wz: i32, every: f32, radius: f32, seed: u32) -> Option<f32> {
    let e = every.max(2.0 * radius + 4.0) as i32;
    let (cx, cz) = (wx.div_euclid(e), wz.div_euclid(e));
    if hash01(cx, cz, seed) >= 0.5 {
        return None;
    }
    let edge = radius + 1.0;
    let room = e as f32 - 2.0 * edge;
    let mx = (cx * e) as f32 + edge + room * hash01(cx, cz, seed ^ 0x51DE);
    let mz = (cz * e) as f32 + edge + room * hash01(cx, cz, seed ^ 0xD0E5);
    Some(((wx as f32 + 0.5 - mx).powi(2) + (wz as f32 + 0.5 - mz).powi(2)).sqrt())
}

/// A habitat range: 1 inside, easing to 0 just past either end (open at 0 and 1).
fn band(x: f32, [lo, hi]: [f32; 2]) -> f32 {
    let below = if lo <= 0.0 { 1.0 } else { smoothstep(lo - 0.1, lo + 0.06, x) };
    let above = if hi >= 1.0 { 1.0 } else { 1.0 - smoothstep(hi - 0.06, hi + 0.1, x) };
    below * above
}

fn warmth(p: &Plant, t: f32) -> f32 {
    smoothstep(p.cold_c, p.cold_c + 2.5, t) * (1.0 - smoothstep(p.warm_c - 2.5, p.warm_c, t))
}

/// A plant ready to place: its index, soils as a material mask, and its patch field.
struct Candidate {
    plant: usize,
    share: f32,
    hardy: bool,
    soils: u32,
    under: u8,
    patches: Simplex,
}

/// Conifer forests carpet their floor with needles: grass under a spruce, fir or pine crown
/// (two foliage blocks or more above it; one, now and then, so the edge is ragged) turns to
/// podzol (`Material::Moor`), as their shade and acid litter kill it. Run before
/// [`ground_cover`], so the plants grow on it: ferns, moss, bilberry rather than meadow grass.
pub fn needle_floor(area: &mut Area, trees: &[PlacedTree]) {
    let (w, h) = (area.w, area.h);
    let mut count = vec![0u8; w * h];
    for t in trees.iter().filter(|t| matches!(t.leaf, "spruce" | "fir" | "pine")) {
        for (p, v) in t.voxels() {
            let (x, z) = (p[0] - area.x0, p[2] - area.z0);
            if !matches!(v, Voxel::Leaves { .. }) || x < 0 || z < 0 || x >= w as i32 || z >= h as i32 {
                continue;
            }
            let c = &mut count[z as usize * w + x as usize];
            *c = c.saturating_add(1);
        }
    }
    for (i, &c) in count.iter().enumerate() {
        let (wx, wz) = (area.x0 + (i % w) as i32, area.z0 + (i / w) as i32);
        let under = c >= 2 || (c == 1 && hash01(wx, wz, 0x9EED) < 0.4);
        if under
            && !area.water[i].is_finite()
            && matches!(Material::from_u8(area.mat[i]), Material::Grass | Material::Downs)
        {
            area.mat[i] = Material::Moor as u8;
        }
    }
}

/// The ground plants of `area`, one per column at most (row-major, as the area). `trees` are
/// the trees standing on and around it (see [`GROUND_MARGIN`]); their foliage shades the
/// ground. Biomes come from the continent's regions as `s` has them now.
pub fn ground_cover(c: &Continent, s: &Settings, area: &Area, trees: &[PlacedTree]) -> Vec<Option<GroundPlant>> {
    ground_cover_within(c, s, area, trees, [0, 0, area.w, area.h])
}

/// [`ground_cover`] for only the columns of `area` from `within` [x0, z0] up to [x1, z1]
/// (exclusive; as the area indexes them), the same plants there; none elsewhere. The rest of
/// the area still counts as their surroundings (its water, its trees' shade, its hollows).
pub fn ground_cover_within(
    c: &Continent,
    s: &Settings,
    area: &Area,
    trees: &[PlacedTree],
    within: [usize; 4],
) -> Vec<Option<GroundPlant>> {
    let (w, h) = (area.w, area.h);
    let [x0, z0, x1, z1] = [within[0].min(w), within[1].min(h), within[2].min(w), within[3].min(h)];
    let mut out = vec![None; w * h];
    let biomes: Vec<Biome> = c.region_biomes(s);
    let plants = builtin_plants();
    let by_id: HashMap<&str, usize> = plants.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
    // Each biome's plants, its largest share, and how many of them are weighed.
    let lists: Vec<(Vec<Candidate>, f32, usize)> = biomes
        .iter()
        .map(|b| {
            let list: Vec<Candidate> = b
                .plants
                .iter()
                .filter(|ch| ch.share > 0.0)
                .filter_map(|ch| {
                    let i = *by_id.get(ch.plant.as_str())?;
                    let p = &plants[i];
                    let mut soils = p
                        .soils
                        .iter()
                        .filter_map(|n| MATERIAL_NAMES.iter().position(|m| m == n))
                        .fold(0u32, |m, k| m | 1 << k);
                    if ch.hardy {
                        soils |= HARDY_SOILS
                            .iter()
                            .filter_map(|n| MATERIAL_NAMES.iter().position(|m| m == n))
                            .fold(0u32, |m, k| m | 1 << k);
                    }
                    let under = match p.under.as_str() {
                        "broadleaf" => 1,
                        "conifer" => 2,
                        _ => 0,
                    };
                    let seed =
                        p.id.bytes().fold(s.seed ^ 0x9A7C_4E11, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
                    Some(Candidate {
                        plant: i,
                        share: ch.share,
                        hardy: ch.hardy,
                        soils,
                        under,
                        patches: Simplex::new(seed),
                    })
                })
                .collect();
            let most = list.iter().map(|c| c.share).fold(0.0, f32::max);
            let long = list.iter().any(|c| c.plant >= SHORT_LIST_PLANTS);
            (list, most, if long { LIST_MAX } else { SHORT_LIST_MAX })
        })
        .collect();
    if lists.iter().all(|(l, ..)| l.is_empty()) || biomes.iter().all(|b| b.ground.cover <= 0.0) {
        return out;
    }

    // Shade: foliage blocks above each column, all of it and the broadleaf and conifer parts.
    let mut shade = vec![[0u16; 3]; w * h];
    for t in trees {
        let needles = matches!(t.leaf, "spruce" | "pine");
        for (p, v) in t.voxels() {
            if !matches!(v, Voxel::Leaves { .. }) {
                continue;
            }
            let (x, z) = (p[0] - area.x0, p[2] - area.z0);
            if x < 0 || z < 0 || x >= w as i32 || z >= h as i32 {
                continue;
            }
            let e = &mut shade[z as usize * w + x as usize];
            e[0] = e[0].saturating_add(1);
            e[if needles { 2 } else { 1 }] = e[if needles { 2 } else { 1 }].saturating_add(1);
        }
    }
    // Distance to water, in blocks, up to WET_REACH.
    let mut wet = vec![u32::MAX; w * h];
    let mut queue = VecDeque::new();
    for (i, d) in wet.iter_mut().enumerate() {
        if area.water[i].is_finite() {
            *d = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let d = wet[i] + 1;
        if d > WET_REACH {
            continue;
        }
        let (x, z) = (i % w, i / w);
        for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (z > 0, i.wrapping_sub(w)), (z + 1 < h, i + w)]
        {
            if ok && wet[j] > d {
                wet[j] = d;
                queue.push_back(j);
            }
        }
    }

    // Hollows hold water and hummocks dry out: each column against the mean height around it,
    // from a summed-area table.
    const HOLLOW_R: usize = 4;
    let mut sum = vec![0.0f64; (w + 1) * (h + 1)];
    for z in 0..h {
        for x in 0..w {
            sum[(z + 1) * (w + 1) + x + 1] =
                area.top[z * w + x] as f64 + sum[z * (w + 1) + x + 1] + sum[(z + 1) * (w + 1) + x]
                    - sum[z * (w + 1) + x];
        }
    }
    let hollow = |x: usize, z: usize| -> f32 {
        let (xa, za, xb, zb) = (
            x.saturating_sub(HOLLOW_R),
            z.saturating_sub(HOLLOW_R),
            (x + HOLLOW_R + 1).min(w),
            (z + HOLLOW_R + 1).min(h),
        );
        let total = sum[zb * (w + 1) + xb] - sum[za * (w + 1) + xb] - sum[zb * (w + 1) + xa] + sum[za * (w + 1) + xa];
        (total / ((xb - xa) * (zb - za)) as f64) as f32 - area.top[z * w + x]
    };

    let seed = s.seed ^ 0x6A0D_C0FE;
    for z in z0..z1 {
        for x in x0..x1 {
            let i = z * w + x;
            let (wx, wz) = (area.x0 + x as i32, area.z0 + z as i32);
            // The biome: across a border, each region's plants in proportion to its weight (a
            // sand sea's to its border, as its ground).
            let blend = sand_sea(c.layout.blend(wx as f32 + 0.5, wz as f32 + 0.5), &biomes);
            let mut r = hash01(wx, wz, seed ^ 0xB10D);
            let mut k = blend.main();
            for (j, wj) in blend.iter() {
                if r < wj {
                    k = j;
                    break;
                }
                r -= wj;
            }
            let (Some(b), Some((list, most, weighed))) = (biomes.get(k), lists.get(k)) else { continue };
            if b.ground.cover <= 0.0 || list.is_empty() {
                continue;
            }
            // Water plants want still, shallow, fresh water: floating ones up to 2.5 blocks deep,
            // reeds one block. Seagrass grows on the bed under 1 to 10 blocks of any water, tall
            // seagrass under at least 2.
            let floating = area.water[i].is_finite();
            let (mut float_ok, mut wade_ok, mut sunk_ok, mut sunk_tall_ok, mut kelp_ok) =
                (false, false, false, false, false);
            if floating {
                let depth = area.water[i] - area.top[i];
                sunk_ok = (1.0..=10.0).contains(&depth);
                sunk_tall_ok = (2.0..=10.0).contains(&depth);
                // Kelp in the sea, three to thirty blocks down.
                kelp_ok = area.water[i] <= c.sea + 0.01 && (3.0..=30.0).contains(&depth);
            }
            if floating {
                let depth = area.water[i] - area.top[i];
                let level = area.water[i];
                let still = [i.wrapping_sub(1), i + 1, i.wrapping_sub(w), i + w]
                    .iter()
                    .filter(|&&j| j < w * h && area.water[j].is_finite())
                    .all(|&j| (area.water[j] - level).abs() < 0.01);
                let fresh = level != c.sea;
                float_ok = (0.3..=2.5).contains(&depth) && fresh && still;
                wade_ok = level.floor() - area.top[i].round() == 1.0 && fresh;
                if !float_ok && !wade_ok && !sunk_ok && !kelp_ok {
                    continue;
                }
            }
            let mat = Material::from_u8(area.mat[i]);
            let light = (-0.3 * shade[i][0] as f32).exp();
            let temp = area.climate[2 * i] as f32 - 64.0;
            let moisture = if floating {
                1.0
            } else {
                let precip = area.climate[2 * i + 1] as f32 * 16.0;
                let mut m = 0.1 + 0.45 * (precip / 2000.0).clamp(0.0, 1.0) + 0.3 * b.inputs.water_table;
                if wet[i] <= WET_REACH {
                    m += 0.35 * (1.0 - wet[i] as f32 / WET_REACH as f32);
                }
                m += match mat {
                    Material::Moor => 0.15,
                    Material::Sand | Material::RedSand | Material::Gravel => -0.15,
                    Material::Downs => -0.05,
                    _ => 0.0,
                };
                // Mire and mud are wet through, but their hummocks still stand out of it.
                if matches!(mat, Material::Marsh | Material::Mud) {
                    m = m.max(0.85);
                }
                m += 0.25 * (hollow(x, z) / 0.75).clamp(-1.0, 1.0);
                // Steep ground sheds water.
                let top = area.top[i];
                let slope =
                    [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (z > 0, i.wrapping_sub(w)), (z + 1 < h, i + w)]
                        .iter()
                        .filter(|(ok, _)| *ok)
                        .map(|&(_, j)| (area.top[j] - top).abs())
                        .fold(0.0f32, f32::max);
                m -= 0.1 * (slope - 0.5).clamp(0.0, 1.5);
                m.clamp(0.0, 1.0)
            };
            // Plants that grow only in clumps: a clump's columns hold it now and then where it
            // suits them, and nothing else, nor do those a block round it.
            let mut clumped = false;
            for cand in list.iter() {
                let p = &plants[cand.plant];
                let [every, radius] = p.clumps;
                if every <= 0.0 || floating || cand.soils & (1u32 << area.mat[i]) == 0 {
                    continue;
                }
                let clump_seed = seed ^ (cand.plant as u32).wrapping_mul(0x9E37_79B9);
                let Some(d) = clump_distance(wx, wz, every, radius, clump_seed) else { continue };
                let fit = band(light, p.light) * band(moisture, p.moisture) * warmth(p, temp);
                if d > radius + 1.0 || fit <= 0.25 {
                    continue;
                }
                clumped = true;
                if d <= radius && hash01(wx, wz, clump_seed ^ 0xC1A5) < 0.65 {
                    out[i] = Some(GroundPlant {
                        plant: cand.plant as u16,
                        amount: 1,
                        facing: (hash(wx, wz, clump_seed ^ 0xFACE) & 3) as u8,
                    });
                }
                break;
            }
            if clumped {
                continue;
            }
            // How well each plant suits this spot, in patches. First without the patches (no more
            // than 1 + patchiness times as many), so a spot left bare whatever they are is
            // passed over before they are worked out.
            let mut fits = [0.0f32; LIST_MAX];
            let mut bound = 0.0;
            let most_patch = 1.0 + b.ground.patchiness.abs();
            for (n, cand) in list.iter().enumerate().take(*weighed) {
                let p = &plants[cand.plant];
                if p.clumps[0] > 0.0 {
                    continue;
                }
                let fits_water = match p.form {
                    PlantForm::Floating => floating && float_ok,
                    PlantForm::Emergent => !floating || wade_ok,
                    PlantForm::Submerged => floating && sunk_ok,
                    PlantForm::SubmergedTall => floating && sunk_tall_ok,
                    PlantForm::Kelp => floating && kelp_ok,
                    _ => !floating,
                };
                if !fits_water || (p.form != PlantForm::Floating && cand.soils & (1u32 << area.mat[i]) == 0) {
                    continue;
                }
                if p.near_water > 0 && wet[i] > p.near_water {
                    continue;
                }
                if p.apart {
                    let hc = hash(wx.div_euclid(3), wz.div_euclid(3), seed ^ 0xCAC7);
                    if wx.rem_euclid(3) != (hc & 1) as i32 || wz.rem_euclid(3) != (hc >> 1 & 1) as i32 {
                        continue;
                    }
                }
                let canopy = match cand.under {
                    1 => (shade[i][1] as f32 / 2.0).min(1.0),
                    2 => (shade[i][2] as f32 / 2.0).min(1.0),
                    _ => 1.0,
                };
                let fit = if cand.hardy {
                    band(light, p.light) * canopy
                } else {
                    band(light, p.light) * band(moisture, p.moisture) * warmth(p, temp) * canopy
                };
                if fit <= 0.0 {
                    continue;
                }
                fits[n] = fit;
                bound += cand.share * fit * most_patch;
            }
            if bound <= 0.0 || hash01(wx, wz, seed) >= b.ground.cover * (bound / most).min(1.0) {
                continue;
            }
            let mut weights = [0.0f32; LIST_MAX];
            let mut total = 0.0;
            for (n, cand) in list.iter().enumerate().take(*weighed) {
                let fit = fits[n];
                if fit <= 0.0 {
                    continue;
                }
                let patch_m = b.ground.patch_m / s.world.meters_per_block.max(0.05);
                let field = 0.5 + 0.5 * cand.patches.fbm(wx as f64 / patch_m as f64, wz as f64 / patch_m as f64, 2);
                let patch = 1.0 + b.ground.patchiness * (2.0 * smoothstep(0.3, 0.7, field) - 1.0);
                weights[n] = cand.share * fit * patch;
                total += weights[n];
            }
            if total <= 0.0 {
                continue;
            }
            let presence = b.ground.cover * (total / most).min(1.0);
            if hash01(wx, wz, seed) >= presence {
                continue;
            }
            let mut r = hash01(wx, wz, seed ^ 0x5E1E) * total;
            let mut pick = 0;
            for (n, wn) in weights.iter().enumerate().take(list.len()) {
                if r < *wn {
                    pick = n;
                    break;
                }
                r -= wn;
            }
            let hv = hash(wx, wz, seed ^ 0xFACE);
            let p = &plants[list[pick].plant];
            out[i] = Some(if matches!(p.form, PlantForm::Column | PlantForm::Kelp) {
                let [lo, hi] = p.height;
                let tall = lo.max(1) + ((hv >> 2) % (hi.saturating_sub(lo) as u32 + 1)) as u8;
                let top = !p.top.is_empty() && hash01(wx, wz, seed ^ 0x70B) < p.top_chance;
                GroundPlant { plant: list[pick].plant as u16, amount: tall, facing: top as u8 }
            } else {
                // Litter lies thicker in deeper shade; flower beds in the open have one or two.
                let amount = 1 + ((hv >> 2) % 4).min((4.0 * (1.0 - light).max(0.4)) as u32) as u8;
                GroundPlant { plant: list[pick].plant as u16, amount: amount.clamp(1, 4), facing: (hv & 3) as u8 }
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lists are cut at 32 only where they name none but the plants there were then, so the
    /// number of those must stay as it is: new plants go after kelp, never before it.
    #[test]
    fn plants_that_came_before_long_lists_keep_their_places() {
        let plants = builtin_plants();
        assert_eq!(plants[SHORT_LIST_PLANTS - 1].id, "kelp");
        assert_eq!(plants[SHORT_LIST_PLANTS].id, "moss_campion");
    }

    /// Every plant a built-in continent names exists and is weighed, or it would never grow.
    #[test]
    fn every_plant_of_a_built_in_continent_can_grow() {
        for built_in in crate::presets::builtin_biomes() {
            let (id, b) = (built_in.id, built_in.biome);
            let long = b.plants.iter().any(|p| {
                builtin_plants().iter().position(|q| q.id == p.plant).expect("a plant there is") >= SHORT_LIST_PLANTS
            });
            assert!(b.plants.len() <= if long { LIST_MAX } else { SHORT_LIST_MAX }, "{id} names too many plants");
        }
    }
}
