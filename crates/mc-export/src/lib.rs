//! Writes an area of a terrain-core world into a playable Minecraft Java save: region files
//! of full chunks, a level.dat whose overworld outside the area is a flat ocean, an icon,
//! and (when the terrain is taller than vanilla allows) a datapack that raises the world
//! height.
//!
//! Partial-block heights (multiples of 1/8 block) are written as vanilla snow layers on snow
//! and, when SRTG is installed, as its layer blocks on everything else;
//! without the mod they round to whole blocks. Lighting and height maps are left for the
//! game to compute when chunks first load.
//!
//! With the mod (0.2 or later), the biomes' trees are planted too, built of its branch and
//! foliage blocks and vanilla logs, and (0.3 or later) their ground plants (see
//! terrain-core's `flora`).

// Everything public says what it is: one without a doc comment is a warning.
#![warn(missing_docs)]

pub mod blocks;
mod caves;
pub mod nbt;
mod ores;
pub mod structures;

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use flate2::write::{GzEncoder, ZlibEncoder};
use flate2::Compression;
use rayon::prelude::*;
use terrain_core::flora::{self, builtin_plants, PlantForm, VBlock, Voxel, LEAVES, MAX_REACH, WOODS};
use terrain_core::noise::hash01;
use terrain_core::{generate_area, Area, Continent, Material, Settings};

use blocks::{
    band_block, banded_from, biome_for, bits_for, layer_for, layers_for, material, pack, snow_layers, state_count,
    Block, State, WET_WOOD,
};
use nbt::{compound, Tag};

/// Lowest block of the overworld (vanilla).
pub const MIN_Y: i32 = -64;
/// Tallest overworld a datapack may declare with `MIN_Y` (top block Y 2031).
pub const MAX_HEIGHT: i32 = 2096;
const VANILLA_HEIGHT: i32 = 384;
const PACK_NAME: &str = "terrain_tool";

/// The Minecraft version the save is written for, read from the user's client jar.
#[derive(Clone, Debug)]
pub struct McVersion {
    /// Chunk and level DataVersion, e.g. 4325 for 1.21.5, 5023 for 26.3.
    pub data_version: i32,
    /// Its name, e.g. "1.21.5" or "26.3": for messages, and for a 26.3 save's level.dat.
    pub name: String,
    /// Data pack format (major), e.g. 71 for 1.21.5, 121 for 26.3.
    pub pack_format: i32,
    /// The vanilla `data/minecraft/dimension_type/overworld.json`, used as the template
    /// when the world height has to be raised. Its schema changes between versions, so it
    /// must come from the version that will open the world.
    pub overworld_dimension: Option<String>,
}

/// The two save layouts the exporter writes, each checked against a world the game wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFormat {
    /// 1.21.5: regions in `region/`, everything in level.dat, block states as compounds.
    /// Newer games upgrade it on load, so it also serves versions between the two.
    V1_21_5,
    /// 26.3: regions in `dimensions/minecraft/overworld/region/`, world generation in
    /// `data/minecraft/world_gen_settings.dat`, block states as strings (default state) or
    /// compounds (with properties).
    V26_3,
}

/// DataVersion of 1.21.5, the oldest version the exporter supports.
pub const DATA_VERSION_1_21_5: i32 = 4325;
/// DataVersion of 26.3, the first version whose native layout the exporter writes.
pub const DATA_VERSION_26_3: i32 = 5023;
/// From this data pack format on, pack.mcmeta declares `min_format`/`max_format`.
const RANGED_PACK_FORMAT: i32 = 82;

impl McVersion {
    /// The layout a save for this version is written in: 26.3's own from 26.3 on, else 1.21.5's.
    pub fn save_format(&self) -> SaveFormat {
        if self.data_version >= DATA_VERSION_26_3 {
            SaveFormat::V26_3
        } else {
            SaveFormat::V1_21_5
        }
    }

    /// DataVersion stamped on what we write: the game's own for the native 26.3 layout,
    /// otherwise 1.21.5's (the format actually written) so newer games upgrade it.
    fn written_data_version(&self) -> i32 {
        match self.save_format() {
            SaveFormat::V26_3 => self.data_version,
            SaveFormat::V1_21_5 => DATA_VERSION_1_21_5,
        }
    }
}

/// What [`export`] writes, and where: the square of the world, the save's folder and name, the
/// game it is for, and which of SRTG's blocks, plants and structures go into it.
#[derive(Clone, Debug)]
pub struct ExportOptions {
    /// The game's `saves` folder: the world's own folder is made in it.
    pub saves_dir: PathBuf,
    /// Folder and world name. A suffix is added if a world of that name already exists.
    pub name: String,
    /// North-west corner and width of the exported square, in blocks (aligned to chunks).
    pub x0: i32,
    /// The square's north edge (its least z) in blocks, rounded down to a chunk's edge as `x0` is.
    pub z0: i32,
    /// The square's width in blocks, rounded up to whole chunks (one at least).
    pub size: i32,
    /// Whether the world's game mode is creative (survival if not).
    pub creative: bool,
    /// The game version the save is written for.
    pub mc: McVersion,
    /// Write partial heights as SRTG's layer blocks (26.3 saves only). The
    /// world then needs the mod: without it the game can't read those chunk sections.
    pub layer_blocks: bool,
    /// Plant the biomes' trees (26.3 saves only). They are the mod's branch and foliage
    /// blocks, added in its version 0.2, so the world then needs that mod.
    pub trees: bool,
    /// Plant the biomes' ground plants (26.3 saves only). Some are the mod's (heather, cotton
    /// grass, added in 0.3), and leaf litter stays on layers only with it.
    pub plants: bool,
    /// Build the continent's structures (26.3 saves only), as the mod's generator would for a
    /// continent of these recipe names (its regions' biomes' names are added): their blocks,
    /// their chests' loot, their signs, their animals. None: no structures.
    pub structures: Option<Vec<String>>,
}

/// What an [`export`] wrote.
#[derive(Clone, Debug)]
pub struct ExportReport {
    /// The new save's folder.
    pub path: PathBuf,
    /// The world's name, and its folder's: the one asked for, without the characters a folder's
    /// name can't have, and with a number after it if a world of that name was there.
    pub name: String,
    /// Chunks written.
    pub chunks: usize,
    /// Region files of chunks written.
    pub regions: usize,
    /// The size in bytes of its region files (the chunks', and the entities' if there are any).
    pub bytes: u64,
    /// Overworld height the save declares (384 is vanilla).
    pub world_height: i32,
    /// How high it reaches: the y above its highest ground or water, or the y of the highest block
    /// of a tree or a structure if that is higher.
    pub max_y: i32,
    /// Where players spawn (x, y, z): on the land nearest the middle of the square, or above the
    /// water in the middle if no land is near it.
    pub spawn: [i32; 3],
    /// How long the export took, in milliseconds.
    pub ms: f64,
    /// Whether partial heights were written as mod layer blocks.
    pub layer_blocks: bool,
    /// Trees planted (counted where their trunks stand).
    pub trees: usize,
    /// Ground plants placed.
    pub plants: usize,
    /// Structures built in it (any part of them).
    pub structures: usize,
}

/// What an overlay block may replace.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Foliage: air only.
    Foliage,
    /// Branches and logs: air, partial blocks and (other trees') foliage.
    Wood,
    /// A trunk's buried base: anything but bedrock, so the trunk stands in the ground; but not
    /// the ground's top layer, which stays under the trunk (the mod draws the trunk's foot down
    /// to the smooth surface; a trunk through the layer left a pit around it).
    Root,
    /// Ground plants: air only, after the trees.
    Plant,
    /// The lower half of a plant standing in water (reeds): water only.
    Submerged,
    /// A structure's block (air included, which carves): anything but bedrock, last of all.
    Build,
}

/// A block of a tree or a ground plant, inside its chunk.
#[derive(Clone, Copy)]
struct Overlay {
    x: u8,
    z: u8,
    y: i32,
    state: State,
    kind: Kind,
}

/// Which partial-height blocks a save can hold.
#[derive(Clone, Copy)]
pub struct Partials {
    /// Vanilla snow layers (needs block properties in the palette).
    pub snow: bool,
    /// SRTG's layer blocks.
    pub mod_layers: bool,
    /// Worlds of vanilla blocks: every partial height (snow too) rounds up to a whole block,
    /// so what stands on a layer's cell (trees, plants, fallen logs) stands on the block.
    pub whole: bool,
}

/// Everything about one column the chunk writer needs.
#[derive(Clone, Copy)]
struct Column {
    /// Solid blocks occupy y < full.
    full: i32,
    /// A partial block (snow or mod layers) sitting at y == full, or air.
    cap: State,
    /// Water occupies full <= y < water_top.
    water_top: i32,
    ice: bool,
    surface: Block,
    sub: Block,
    soil: i32,
    deep: Block,
    /// Depth below the surface from which blocks follow the canyon's coloured beds.
    banded_from: i32,
    /// The material whose beds the column shows below `banded_from`.
    bands: Material,
    /// Below this the rock is the basement's, whatever the surface: stone, deepslate under
    /// Y 0 (see `basement`).
    basement: i32,
    /// Caves may carve this column below this y (see `cave_tops`).
    cave_top: i32,
    /// Its kinds of caves.
    cave: caves::CaveCol,
    /// Worlds from mod 0.26: its caves below the sea's level flooded (1), kept out of as a band
    /// of rock round the flooded (2), or dry (0).
    flood: u8,
    biome: &'static str,
}

fn plan_column(a: &Area, i: usize, sea: f32, top_limit: i32, partials: Partials, generation: u32) -> Column {
    let top = a.top[i];
    let mat = material(a.mat[i]);
    let temp = a.climate[2 * i] as f32 - 64.0;
    let precip = a.climate[2 * i + 1] as f32 * 16.0;
    let (mut surface, sub, deep) = layers_for(mat);
    if mat == Material::Coral {
        surface = blocks::coral_block(a.x0 + (i % a.w) as i32, a.z0 + (i / a.w) as i32);
    }
    let water = a.water[i];
    // The partial block this column's surface would use, if the save can hold it.
    let layer = |n: u8| -> Option<State> {
        if mat == Material::Snow {
            partials.snow.then(|| snow_layers(n).into())
        } else {
            layer_for(mat).filter(|_| partials.mod_layers).map(|l| State::layer(l, n))
        }
    };
    let n = (top.fract() * 8.0).round() as u8;
    let (full, cap) = match (n, water.is_finite()) {
        // A layer's cell as a whole block, the column a block higher (rounded up).
        (1..=7, false) if partials.whole => (top.floor() as i32 + 1, State::AIR),
        (1..=7, false) => match layer(n) {
            Some(cap) => (top.floor() as i32, cap),
            None => (top.round() as i32, State::AIR),
        },
        // A whole-block top is a full layer too, so the mod draws all the ground as one smooth
        // surface; a plain block there would stand out as a flat step on every contour.
        (_, false) => match layer(8) {
            Some(cap) => (top.round() as i32 - 1, cap),
            None => (top.round() as i32, State::AIR),
        },
        _ => (top.round() as i32, State::AIR),
    };
    // Grass under a layer would die back to dirt in game (no light reaches it), so start
    // it as the dirt it would become.
    if cap != State::AIR && surface == Block::GrassBlock {
        surface = sub;
    }
    let full = full.clamp(MIN_Y + 1, top_limit);
    let water_top = if water.is_finite() { (water as i32).min(top_limit) } else { full };
    let (x, z) = (a.x0 + (i % a.w) as i32, a.z0 + (i / a.w) as i32);
    // Clay in patches on the beds of shallow lakes and rivers (worlds from 0.26).
    let (mut surface, mut sub) = (surface, sub);
    if generation >= 1
        && water.is_finite()
        && water != sea
        && water - top <= 6.0
        && matches!(mat, Material::Mud | Material::Sand | Material::Gravel | Material::Grass | Material::Marsh)
        && caves::noise3(x as f64 / 9.0, 0.37, z as f64 / 9.0, 0xC1A7) > 0.3
    {
        surface = Block::Clay;
        sub = Block::Clay;
    }
    Column {
        full,
        cap,
        water_top,
        ice: water.is_finite() && temp < -3.0,
        surface,
        sub,
        soil: a.soil[i] as i32,
        deep,
        banded_from: banded_from(mat, a.soil[i] as i32).unwrap_or(i32::MAX),
        bands: mat,
        basement: basement(x, z, sea, full, a.soil[i] as i32),
        cave_top: MIN_Y,
        cave: caves::CaveCol::NONE,
        flood: 0,
        biome: biome_for(
            temp,
            precip,
            mat,
            water.is_finite().then(|| (water - top, water == sea)),
            generation >= 1 && top <= sea + 3.0,
            blocks::RockBiome::of(generation, a.above_snowline[i]),
        ),
    }
}

/// A column as seen from afar (Distant Horizons' level of detail): its ground's blocks from the
/// top down (the surface, the soil under it, the rock under that), the partial block on it, its
/// water and its biome; no caves, ores or plants.
#[derive(Clone, Copy, Debug)]
pub struct LodColumn {
    /// Solid blocks occupy y < full.
    pub full: i32,
    /// The partial block on it (snow, a mod layer), or air.
    pub cap: State,
    /// Water occupies full <= y < water_top.
    pub water_top: i32,
    /// Its water's top frozen.
    pub ice: bool,
    /// Its top whole block (the one at y `full - 1`).
    pub surface: State,
    /// The soil under its top block, `soil` blocks deep.
    pub sub: State,
    /// The rock under its soil: stone where the basement comes up to the soil.
    pub deep: State,
    /// How deep its soil (`sub`) goes under the surface.
    pub soil: i32,
    /// Its biome (an index into the biomes, `blocks::biome_index`).
    pub biome: u8,
}

/// Column `i` of `area` (at any stride) as seen from afar.
pub fn lod_column(a: &Area, i: usize, sea: f32, o: &PlanOptions) -> LodColumn {
    lod_of(&plan_column(a, i, sea, o.top_limit, o.partials, o.generation))
}

fn lod_of(c: &Column) -> LodColumn {
    LodColumn {
        full: c.full,
        cap: c.cap,
        water_top: c.water_top,
        ice: c.ice,
        surface: c.surface.into(),
        sub: c.sub.into(),
        deep: if c.deep == Block::Stone || c.full - c.soil - 1 < c.basement {
            Block::Stone.into()
        } else {
            c.deep.into()
        },
        soil: c.soil,
        biome: blocks::biome_index(c.biome),
    }
}

/// Each column's caves (`cave_at` gives a block's biome's) and how high they may reach in it
/// (`area` is generated `m` wider on
/// every side): 6 blocks under the ground, 10 under water, and never within 4 blocks across
/// of water above 4 blocks under its bed, so no water ever meets a cave; under loose sand and
/// gravel, and ice, below all of it, so nothing falls in. Bare rock, and steep turf, away from
/// water (6 blocks) and tree trunks (2) lets them through the surface: mouths in cliffs,
/// mountainsides and hillsides. Lava tubes follow the ground smoothed over a dozen blocks and
/// reach 2 blocks under it where it's dry and firm; ice caves hollow glaciers' ice and firn at
/// least 8 thick (opening where bare ice is 3 to 7) away from water.
#[allow(clippy::too_many_arguments)]
fn cave_tops(
    area: &Area,
    w: usize,
    h: usize,
    m: usize,
    cols: &mut [Column],
    trunks: &[(i32, i32)],
    cave_at: &dyn Fn(i32, i32) -> caves::CaveCol,
) {
    use Material::*;
    let (gw, gh) = (area.w, area.h);
    let wet: Vec<bool> = (0..gw * gh).map(|i| area.water[i].is_finite() && area.water[i] > area.top[i]).collect();
    let mut trunk_near = vec![false; w * h];
    let (tx0, tz0) = (area.x0 + m as i32, area.z0 + m as i32);
    for &(tx, tz) in trunks {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let (x, z) = (tx - tx0 + dx, tz - tz0 + dz);
                if x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h {
                    trunk_near[z as usize * w + x as usize] = true;
                }
            }
        }
    }
    // Water within 6 blocks of a column (a summed-area table of the wet ones), and 4 blocks
    // under the lowest wet ground within 4 (a minimum over rows, then over columns).
    let mut wet_sum = vec![0u32; (gw + 1) * (gh + 1)];
    for z in 0..gh {
        for x in 0..gw {
            wet_sum[(z + 1) * (gw + 1) + x + 1] =
                wet[z * gw + x] as u32 + wet_sum[z * (gw + 1) + x + 1] + wet_sum[(z + 1) * (gw + 1) + x]
                    - wet_sum[z * (gw + 1) + x];
        }
    }
    let wet_within = |cx: usize, cz: usize, r: usize| {
        let (xa, za, xb, zb) = (cx.saturating_sub(r), cz.saturating_sub(r), (cx + r + 1).min(gw), (cz + r + 1).min(gh));
        wet_sum[zb * (gw + 1) + xb] + wet_sum[za * (gw + 1) + xa]
            > wet_sum[za * (gw + 1) + xb] + wet_sum[zb * (gw + 1) + xa]
    };
    let under_wet: Vec<i32> =
        (0..gw * gh).map(|i| if wet[i] { area.top[i].floor() as i32 - 4 } else { i32::MAX }).collect();
    let mut row_least = vec![i32::MAX; gw * gh];
    for z in 0..gh {
        for x in 0..gw {
            let (a, b) = (x.saturating_sub(4), (x + 4).min(gw - 1));
            row_least[z * gw + x] = under_wet[z * gw + a..=z * gw + b].iter().copied().min().unwrap_or(i32::MAX);
        }
    }
    let least_near = |cx: usize, cz: usize| {
        (cz.saturating_sub(4)..=(cz + 4).min(gh - 1)).map(|z| row_least[z * gw + cx]).min().unwrap_or(i32::MAX)
    };
    for z in 0..h {
        for x in 0..w {
            let ai = (z + m) * gw + x + m;
            let col = &mut cols[z * w + x];
            let mut ceiling = if wet[ai] { col.full - 10 } else { col.full - 6 };
            let water_near = wet_within(x + m, z + m, 6);
            if water_near {
                ceiling = ceiling.min(least_near(x + m, z + m));
            }
            let mat = material(area.mat[ai]);
            let loose = matches!(mat, Sand | RedSand | Gravel | Salt | Snow | Ice | Coral);
            if loose {
                ceiling = ceiling.min(col.full - area.soil[ai] as i32 - 3);
            }
            let dry = ceiling == col.full - 6;
            let rock = matches!(
                mat,
                Stone
                    | Andesite
                    | Tuff
                    | Granite
                    | Strata
                    | Caprock
                    | Chalk
                    | Dolomite
                    | Limestone
                    | Sandstone
                    | Basalt
            );
            let turf = matches!(mat, Grass | Moor | CoarseDirt | Downs);
            let steep = || {
                let t = |dx: i32, dz: i32| {
                    let (ax, az) =
                        (((x + m) as i32 + dx).clamp(0, gw as i32 - 1), ((z + m) as i32 + dz).clamp(0, gh as i32 - 1));
                    area.top[az as usize * gw + ax as usize]
                };
                let (gx, gz) = ((t(2, 0) - t(-2, 0)) / 4.0, (t(0, 2) - t(0, -2)) / 4.0);
                gx * gx + gz * gz > 0.3 * 0.3
            };
            if (rock || turf && steep()) && !water_near && !trunk_near[z * w + x] {
                ceiling = col.full + 1;
            }
            let mut cave = cave_at(area.x0 + (x + m) as i32, area.z0 + (z + m) as i32);
            if cave.tubes > 0.0 {
                let (mut sum, mut n) = (0.0, 0.0);
                for dz in (-6i32..=6).step_by(3) {
                    for dx in (-6i32..=6).step_by(3) {
                        let (ax, az) = (
                            ((x + m) as i32 + dx).clamp(0, gw as i32 - 1),
                            ((z + m) as i32 + dz).clamp(0, gh as i32 - 1),
                        );
                        sum += area.top[az as usize * gw + ax as usize];
                        n += 1.0;
                    }
                }
                cave.tube_ground = sum / n;
                cave.tube_top = if ceiling > col.full || !dry { ceiling } else { col.full - 2 };
            }
            if cave.ice > 0.0 && matches!(mat, Ice | Snow) && !water_near {
                // A glacier's ice (under snow above the line where it gathers more than melts)
                // is the column's top `soil` + 1 blocks.
                let thick = col.soil + 1;
                let lo = col.full - thick;
                if thick >= 8 {
                    (cave.ice_lo, cave.ice_hi) = (lo, col.full - 3);
                } else if thick >= 3 && mat == Ice {
                    (cave.ice_lo, cave.ice_hi) = (lo, col.full + 1);
                }
            }
            col.cave_top = if cave.amount > 0.0 { ceiling } else { MIN_Y };
            col.cave = cave;
        }
    }
}

/// The rock under everything: stone, turning to deepslate between Y 0 and −8.
fn basement_rock(x: i32, y: i32, z: i32) -> Block {
    if y < -8 || (y < 0 && hash01(x, z, y as u32 ^ 0xDEE9) < -y as f32 / 8.0) {
        Block::Deepslate
    } else {
        Block::Stone
    }
}

/// Smooth noise in [−1, 1] on a lattice of `cell` blocks.
fn value_noise(x: i32, z: i32, cell: i32, seed: u32) -> f32 {
    let (gx, gz) = (x.div_euclid(cell), z.div_euclid(cell));
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, tz) = (ease(x.rem_euclid(cell) as f32 / cell as f32), ease(z.rem_euclid(cell) as f32 / cell as f32));
    let v = |i: i32, j: i32| hash01(gx + i, gz + j, seed) * 2.0 - 1.0;
    let (a, b) = (v(0, 0) + (v(1, 0) - v(0, 0)) * tx, v(0, 1) + (v(1, 1) - v(0, 1)) * tx);
    a + (b - a) * tz
}

/// Where a column's own rock gives way to the basement: about 24 blocks under the sea (±8,
/// smoothly), so deserts, canyons, chalk and volcanic rock keep their colours in every cliff
/// and the stone with the ores lies under them all; at least four blocks under a sea floor's
/// soil.
fn basement(x: i32, z: i32, sea: f32, full: i32, soil: i32) -> i32 {
    ((sea - 24.0 + 8.0 * value_noise(x, z, 48, 0xBA5E)).round() as i32).min(full - soil - 4)
}

fn block_at(c: &Column, x: i32, y: i32, z: i32) -> State {
    if y == MIN_Y {
        return Block::Bedrock.into();
    }
    if y < MIN_Y + 5 && hash01(x, z, (y - MIN_Y) as u32 ^ 0xBED) < (MIN_Y + 5 - y) as f32 / 5.0 {
        return Block::Bedrock.into();
    }
    if y < c.full {
        let depth = c.full - 1 - y;
        if depth > c.soil && (y < c.basement || c.deep == Block::Stone && depth < c.banded_from) {
            return basement_rock(x, y, z).into();
        }
        if depth >= c.banded_from {
            return band_block(c.bands, y).into();
        }
        return if depth == 0 {
            c.surface
        } else if depth <= c.soil {
            c.sub
        } else {
            c.deep
        }
        .into();
    }
    if y < c.water_top {
        return if c.ice && y == c.water_top - 1 { Block::Ice } else { Block::Water }.into();
    }
    if y == c.full {
        return c.cap;
    }
    State::AIR
}

/// A palette entry. 1.21.5 writes `{Name, Properties}` compounds. 26.3 reads either a plain
/// name (the block's default state) or an `{id, properties}` compound; NBT lists hold one
/// tag type, so a section whose palette needs any properties (`compound_form`) writes every
/// entry as a compound.
fn palette_tag(b: State, format: SaveFormat, compound_form: bool) -> Tag {
    let (name, props) = b.name_props();
    if !compound_form {
        debug_assert!(props.is_empty(), "{name} has properties; write the palette as compounds");
        return Tag::String(name.to_string());
    }
    let (id_key, props_key) = match format {
        SaveFormat::V1_21_5 => ("Name", "Properties"),
        SaveFormat::V26_3 => ("id", "properties"),
    };
    if props.is_empty() {
        return compound([(id_key, name.into())]);
    }
    let p = Tag::Compound(props.iter().map(|(k, v)| (k.to_string(), Tag::String(v.to_string()))).collect());
    compound([(id_key, name.into()), (props_key, p)])
}

/// One chunk as zlib-compressed NBT. `cols` holds the area's 16×16 columns for it, and
/// `overlays` its trees and plants, sorted by height.
fn chunk_bytes(
    cols: &[Column; 256],
    overlays: &[Overlay],
    ores: &ores::ChunkOres,
    caves: &caves::CaveMask,
    marks: &[([i32; 3], String)],
    cx: i32,
    cz: i32,
    data_version: i32,
    format: SaveFormat,
) -> Vec<u8> {
    // Biomes: one per 4×4 column cell, the same at every height.
    let mut biome_names: Vec<&str> = Vec::new();
    let mut cell = [0u16; 16];
    for bz in 0..4 {
        for bx in 0..4 {
            let name = cols[(bz * 4 + 1) * 16 + bx * 4 + 1].biome;
            let k = biome_names.iter().position(|n| *n == name).unwrap_or_else(|| {
                biome_names.push(name);
                biome_names.len() - 1
            });
            cell[bz * 4 + bx] = k as u16;
        }
    }
    let mut biomes = vec![compound([("palette", Tag::List(biome_names.iter().map(|n| Tag::from(*n)).collect()))])];
    if biome_names.len() > 1 {
        let idx: Vec<u16> = (0..64).map(|i| cell[i % 16]).collect();
        biomes = vec![compound([
            ("palette", Tag::List(biome_names.iter().map(|n| Tag::from(*n)).collect())),
            ("data", Tag::LongArray(pack(&idx, bits_for(biome_names.len(), 0)))),
        ])];
    }
    let biomes = biomes.pop().unwrap();

    let top = chunk_top(cols, overlays);
    let mut sections = Vec::new();
    let mut idx = vec![0u16; 4096];
    let mut states = vec![State::AIR; 4096];
    let mut lookup = vec![u16::MAX; state_count()];
    let mut block_entities = Vec::new();
    for sy in (MIN_Y >> 4)..=((top - 1) >> 4) {
        fill_section(cols, overlays, ores, caves, cx, cz, sy, &mut states);
        // The structures' block entities in it, by the block that stands there.
        for (p, nbt) in marks.iter().filter(|(p, _)| p[1] >> 4 == sy) {
            let i = (((p[1] & 15) * 16 + (p[2] & 15)) * 16 + (p[0] & 15)) as usize;
            let Some(id) = block_entity_id(states[i].name_props().0) else { continue };
            let Some(Tag::Compound(mut fields)) = nbt::parse_snbt(if nbt.is_empty() { "{}" } else { nbt }) else {
                continue;
            };
            fields.retain(|(k, _)| !matches!(k.as_str(), "id" | "x" | "y" | "z"));
            fields.push(("id".into(), id.into()));
            fields.push(("x".into(), p[0].into()));
            fields.push(("y".into(), p[1].into()));
            fields.push(("z".into(), p[2].into()));
            fields.push(("keepPacked".into(), 0i8.into()));
            block_entities.push(Tag::Compound(fields));
        }
        let mut palette: Vec<State> = Vec::new();
        for (i, b) in states.iter().enumerate() {
            let slot = &mut lookup[b.index()];
            if *slot == u16::MAX {
                *slot = palette.len() as u16;
                palette.push(*b);
            }
            idx[i] = *slot;
        }
        for b in &palette {
            lookup[b.index()] = u16::MAX;
        }
        // 1.21.5 always writes compounds; 26.3 only when some entry has properties.
        let compound_form = format == SaveFormat::V1_21_5 || palette.iter().any(|b| !b.name_props().1.is_empty());
        let pal = Tag::List(palette.iter().map(|b| palette_tag(*b, format, compound_form)).collect());
        let states = if palette.len() > 1 {
            compound([("palette", pal), ("data", Tag::LongArray(pack(&idx, bits_for(palette.len(), 4))))])
        } else {
            compound([("palette", pal)])
        };
        sections.push(compound([("Y", (sy as i8).into()), ("block_states", states), ("biomes", biomes.clone())]));
    }
    let root = compound([
        ("DataVersion", data_version.into()),
        ("xPos", cx.into()),
        ("zPos", cz.into()),
        ("yPos", (MIN_Y >> 4).into()),
        ("Status", "minecraft:full".into()),
        ("LastUpdate", 0i64.into()),
        ("InhabitedTime", 0i64.into()),
        // Unlit: the game computes lighting (and missing height maps) when it loads the chunk.
        ("isLightOn", 0i8.into()),
        ("sections", Tag::List(sections)),
        ("block_entities", Tag::List(block_entities)),
        ("block_ticks", Tag::List(vec![])),
        ("fluid_ticks", Tag::List(vec![])),
        ("Heightmaps", Tag::Compound(vec![])),
        ("structures", compound([("References", Tag::Compound(vec![])), ("starts", Tag::Compound(vec![]))])),
    ]);
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(&root.to_bytes("")).expect("in-memory write");
    z.finish().expect("in-memory write")
}

/// The block entity a block holds, by its name (as the game registers them); None if it holds
/// none (a mark on a block without one is left out, as the game would).
fn block_entity_id(name: &str) -> Option<String> {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    let id = match n {
        _ if n.ends_with("_hanging_sign") => "hanging_sign",
        _ if n.ends_with("_sign") => "sign",
        _ if n.ends_with("_banner") => "banner",
        _ if n.ends_with("_shelf") => "shelf",
        _ if n.ends_with("_bed") => "bed",
        _ if n.ends_with("shulker_box") => "shulker_box",
        _ if n.ends_with("_head") || n.ends_with("_skull") => "skull",
        "suspicious_sand" | "suspicious_gravel" => "brushable_block",
        "campfire" | "soul_campfire" => "campfire",
        "spawner" => "mob_spawner",
        "chest" | "trapped_chest" | "barrel" | "lectern" | "decorated_pot" | "chiseled_bookshelf" | "furnace"
        | "smoker" | "blast_furnace" | "brewing_stand" | "bell" | "jukebox" | "dispenser" | "dropper" | "hopper"
        | "beehive" | "bee_nest" | "ender_chest" | "enchanting_table" | "crafter" | "vault" | "trial_spawner"
        | "conduit" | "beacon" | "creaking_heart" | "daylight_detector" | "comparator" => n,
        _ => return None,
    };
    Some(format!("minecraft:{id}"))
}

/// An entity chunk (the `entities` folder's form): its entities placed by structures, each
/// given its position and a UUID of its own (the same every export).
fn entity_chunk_bytes(entities: &[([f32; 3], String, String)], cx: i32, cz: i32, data_version: i32) -> Vec<u8> {
    let list: Vec<Tag> = entities
        .iter()
        .filter_map(|(p, id, snbt)| {
            let Some(Tag::Compound(mut fields)) = nbt::parse_snbt(if snbt.is_empty() { "{}" } else { snbt }) else {
                return None;
            };
            fields.retain(|(k, _)| !matches!(k.as_str(), "id" | "Pos" | "UUID"));
            let mut h: u64 = 0x9e37_79b9_7f4a_7c15;
            for v in [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()] {
                h = (h ^ v as u64).wrapping_mul(0x0100_0000_01b3).rotate_left(29);
            }
            for b in id.bytes() {
                h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
            }
            let h2 = h.wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ (h >> 31);
            fields.push(("id".into(), id.as_str().into()));
            fields.push((
                "Pos".into(),
                Tag::List(vec![Tag::Double(p[0] as f64), Tag::Double(p[1] as f64), Tag::Double(p[2] as f64)]),
            ));
            fields.push(("UUID".into(), Tag::IntArray(vec![(h >> 32) as i32, h as i32, (h2 >> 32) as i32, h2 as i32])));
            Some(Tag::Compound(fields))
        })
        .collect();
    let root = compound([
        ("DataVersion", data_version.into()),
        ("Position", Tag::IntArray(vec![cx, cz])),
        ("Entities", Tag::List(list)),
    ]);
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(&root.to_bytes("")).expect("in-memory write");
    z.finish().expect("in-memory write")
}

/// Writes an Anvil region file from (index within the region, compressed chunk) pairs.
pub fn write_region(path: &Path, chunks: &[(usize, Vec<u8>)]) -> io::Result<u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
    let mut header = vec![0u8; 8192];
    let mut body = Vec::new();
    let mut sector = 2u32;
    for (i, data) in chunks {
        let len = data.len() + 1; // compression byte + data
        let sectors = (4 + len).div_ceil(4096) as u32;
        if sectors > 255 {
            return Err(io::Error::other(format!("chunk {i} is too large ({len} bytes)")));
        }
        header[i * 4..i * 4 + 4].copy_from_slice(&((sector << 8) | sectors).to_be_bytes());
        header[4096 + i * 4..4096 + i * 4 + 4].copy_from_slice(&now.to_be_bytes());
        body.extend_from_slice(&(len as u32).to_be_bytes());
        body.push(2); // zlib
        body.extend_from_slice(data);
        body.resize(body.len().next_multiple_of(4096), 0);
        sector += sectors;
    }
    let mut f = fs::File::create(path)?;
    f.write_all(&header)?;
    f.write_all(&body)?;
    Ok((header.len() + body.len()) as u64)
}

fn gzip(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut g = GzEncoder::new(Vec::new(), Compression::default());
    g.write_all(bytes)?;
    g.finish()
}

fn str_list(v: &[&str]) -> Tag {
    Tag::List(v.iter().map(|s| Tag::from(*s)).collect())
}

/// An empty 26.3 save whose overworld SRTG's world of continents makes (its
/// `terraintool:continents` generator, as SRTG's world type sets up), for
/// testing it: the game chooses the spawn, asking the generator. Returns the save's folder.
pub fn write_continents_world(
    saves_dir: &Path,
    name: &str,
    seed: i64,
    creative: bool,
    mc: &McVersion,
) -> io::Result<PathBuf> {
    write_world_with(saves_dir, name, seed, creative, mc, false)
}

/// As [`write_continents_world`], or with `vanilla` vanilla's own overworld (to compare with).
pub fn write_world_with(
    saves_dir: &Path,
    name: &str,
    seed: i64,
    creative: bool,
    mc: &McVersion,
    vanilla: bool,
) -> io::Result<PathBuf> {
    let (dir, name) = unique_dir(saves_dir, name);
    fs::create_dir_all(dir.join("data/minecraft"))?;
    let Tag::Compound(mut dims) = dimensions_tag() else { unreachable!() };
    for (k, v) in dims.iter_mut() {
        if k == "minecraft:overworld" && vanilla {
            *v = compound([
                ("type", "minecraft:overworld".into()),
                (
                    "generator",
                    compound([
                        ("type", "minecraft:noise".into()),
                        (
                            "biome_source",
                            compound([
                                ("type", "minecraft:multi_noise".into()),
                                ("preset", "minecraft:overworld".into()),
                            ]),
                        ),
                        ("settings", "minecraft:overworld".into()),
                    ]),
                ),
            ]);
        } else if k == "minecraft:overworld" {
            *v = compound([
                ("type", "terraintool:overworld".into()),
                (
                    "generator",
                    compound([
                        ("type", "terraintool:continents".into()),
                        ("biome_source", compound([("type", "terraintool:continents".into())])),
                    ]),
                ),
            ]);
        }
    }
    fs::write(
        dir.join("data/minecraft/world_gen_settings.dat"),
        world_gen_settings_v26_3_with(seed, mc.data_version, Tag::Compound(dims))?,
    )?;
    fs::write(dir.join("level.dat"), level_dat_v26_3_with(&name, [0, 80, 0], creative, mc, false, false)?)?;
    Ok(dir)
}

/// An empty 26.3 save whose overworld is vanilla's flat world of `layers` (block, height) from
/// the bottom of the world up, all one biome: a showroom for builds (structure previews).
pub fn write_flat_world(
    saves_dir: &Path,
    name: &str,
    creative: bool,
    mc: &McVersion,
    layers: &[(&str, i32)],
    biome: &str,
) -> io::Result<PathBuf> {
    let (dir, name) = unique_dir(saves_dir, name);
    fs::create_dir_all(dir.join("data/minecraft"))?;
    let Tag::Compound(mut dims) = dimensions_tag() else { unreachable!() };
    let layer = |block: &str, height: i32| compound([("block", block.into()), ("height", height.into())]);
    for (k, v) in dims.iter_mut() {
        if k == "minecraft:overworld" {
            *v = compound([
                ("type", "minecraft:overworld".into()),
                (
                    "generator",
                    compound([
                        ("type", "minecraft:flat".into()),
                        (
                            "settings",
                            compound([
                                ("biome", biome.into()),
                                ("features", 0i8.into()),
                                ("lakes", 0i8.into()),
                                ("layers", Tag::List(layers.iter().map(|(b, h)| layer(b, *h)).collect())),
                                ("structure_overrides", Tag::List(vec![])),
                            ]),
                        ),
                    ]),
                ),
            ]);
        }
    }
    fs::write(
        dir.join("data/minecraft/world_gen_settings.dat"),
        world_gen_settings_v26_3_with(0, mc.data_version, Tag::Compound(dims))?,
    )?;
    let top = -64 + layers.iter().map(|(_, h)| h).sum::<i32>();
    fs::write(dir.join("level.dat"), level_dat_v26_3_with(&name, [0, top, 0], creative, mc, false, false)?)?;
    Ok(dir)
}

/// The three dimensions' generators. Outside the exported area the overworld is a flat ocean
/// (our continents are islands); the nether and end are vanilla.
fn dimensions_tag() -> Tag {
    let layer = |block: &str, height: i32| compound([("block", block.into()), ("height", height.into())]);
    let flat = compound([
        ("type", "minecraft:flat".into()),
        (
            "settings",
            compound([
                ("biome", "minecraft:ocean".into()),
                ("features", 0i8.into()),
                ("lakes", 0i8.into()),
                (
                    "layers",
                    Tag::List(vec![
                        layer("minecraft:bedrock", 1),
                        layer("minecraft:stone", 103),
                        layer("minecraft:water", 23),
                    ]),
                ),
                ("structure_overrides", Tag::List(vec![])),
            ]),
        ),
    ]);
    let noise = |settings: &str, source: Tag| {
        compound([("type", "minecraft:noise".into()), ("settings", settings.into()), ("biome_source", source)])
    };
    compound([
        ("minecraft:overworld", compound([("type", "minecraft:overworld".into()), ("generator", flat)])),
        (
            "minecraft:the_nether",
            compound([
                ("type", "minecraft:the_nether".into()),
                (
                    "generator",
                    noise(
                        "minecraft:nether",
                        compound([("type", "minecraft:multi_noise".into()), ("preset", "minecraft:nether".into())]),
                    ),
                ),
            ]),
        ),
        (
            "minecraft:the_end",
            compound([
                ("type", "minecraft:the_end".into()),
                ("generator", noise("minecraft:end", compound([("type", "minecraft:the_end".into())]))),
            ]),
        ),
    ])
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn data_packs(datapack: bool) -> Tag {
    let enabled: &[&str] = if datapack { &["vanilla", "file/terrain_tool"] } else { &["vanilla"] };
    compound([("Enabled", str_list(enabled)), ("Disabled", Tag::List(vec![]))])
}

fn version_tag(data_version: i32, name: &str) -> Tag {
    compound([("Id", data_version.into()), ("Name", name.into()), ("Series", "main".into()), ("Snapshot", 0i8.into())])
}

/// 26.3's level.dat: world generation, weather and rules live in separate files now.
fn level_dat_v26_3(name: &str, spawn: [i32; 3], creative: bool, mc: &McVersion, datapack: bool) -> io::Result<Vec<u8>> {
    level_dat_v26_3_with(name, spawn, creative, mc, datapack, true)
}

/// 26.3's level.dat; with `initialized` false the game chooses the spawn itself (asking the generator).
fn level_dat_v26_3_with(
    name: &str,
    spawn: [i32; 3],
    creative: bool,
    mc: &McVersion,
    datapack: bool,
    initialized: bool,
) -> io::Result<Vec<u8>> {
    let data = compound([
        ("DataVersion", mc.data_version.into()),
        ("version", 19133i32.into()),
        ("version_history", Tag::List(vec![Tag::Int(mc.data_version)])),
        ("LevelName", name.into()),
        ("GameType", (if creative { 1 } else { 0 }).into()),
        (
            "difficulty_settings",
            compound([("difficulty", "easy".into()), ("hardcore", 0i8.into()), ("locked", 0i8.into())]),
        ),
        ("allowCommands", 1i8.into()),
        // Spawn is already chosen; don't let the game search the (flat) generator for one.
        ("initialized", (initialized as i8).into()),
        ("LastPlayed", now_ms().into()),
        ("Time", 0i64.into()),
        (
            "spawn",
            compound([
                ("pos", Tag::IntArray(spawn.to_vec())),
                ("dimension", "minecraft:overworld".into()),
                ("yaw", 0f32.into()),
                ("pitch", 0f32.into()),
            ]),
        ),
        ("WasModded", 0i8.into()),
        ("ServerBrands", str_list(&["vanilla"])),
        ("DataPacks", data_packs(datapack)),
        ("Version", version_tag(mc.data_version, &mc.name)),
    ]);
    gzip(&compound([("Data", data)]).to_bytes(""))
}

/// 26.3's `data/minecraft/world_gen_settings.dat`.
fn world_gen_settings_v26_3(seed: i64, data_version: i32) -> io::Result<Vec<u8>> {
    world_gen_settings_v26_3_with(seed, data_version, dimensions_tag())
}

fn world_gen_settings_v26_3_with(seed: i64, data_version: i32, dimensions: Tag) -> io::Result<Vec<u8>> {
    let data = compound([
        ("seed", seed.into()),
        ("generate_structures", 0i8.into()),
        ("bonus_chest", 0i8.into()),
        ("dimensions", dimensions),
    ]);
    gzip(&compound([("data", data), ("DataVersion", data_version.into())]).to_bytes(""))
}

/// 1.21.5's level.dat, with world generation inside it.
fn level_dat_v1_21_5(name: &str, seed: i64, spawn: [i32; 3], creative: bool, datapack: bool) -> io::Result<Vec<u8>> {
    let list = str_list;
    let data = compound([
        ("DataVersion", DATA_VERSION_1_21_5.into()),
        ("version", 19133i32.into()),
        ("LevelName", name.into()),
        ("GameType", (if creative { 1 } else { 0 }).into()),
        ("hardcore", 0i8.into()),
        ("Difficulty", 1i8.into()),
        ("DifficultyLocked", 0i8.into()),
        ("allowCommands", 1i8.into()),
        // Spawn is already chosen; don't let the game search the (flat) generator for one.
        ("initialized", 1i8.into()),
        ("LastPlayed", now_ms().into()),
        ("SpawnX", spawn[0].into()),
        ("SpawnY", spawn[1].into()),
        ("SpawnZ", spawn[2].into()),
        ("SpawnAngle", 0f32.into()),
        ("Time", 0i64.into()),
        ("DayTime", 1000i64.into()),
        ("raining", 0i8.into()),
        ("thundering", 0i8.into()),
        ("rainTime", 0i32.into()),
        ("thunderTime", 0i32.into()),
        ("clearWeatherTime", 0i32.into()),
        ("WasModded", 0i8.into()),
        ("ServerBrands", list(&["vanilla"])),
        (
            "WorldGenSettings",
            compound([
                ("seed", seed.into()),
                ("generate_features", 0i8.into()),
                ("bonus_chest", 0i8.into()),
                ("dimensions", dimensions_tag()),
            ]),
        ),
        ("DataPacks", data_packs(datapack)),
        ("Version", version_tag(DATA_VERSION_1_21_5, "1.21.5")),
    ]);
    gzip(&compound([("Data", data)]).to_bytes(""))
}

/// Vanilla 1.21.5 overworld dimension type, used if the jar's copy isn't available.
const OVERWORLD_FALLBACK: &str = r##"{"ambient_light":0.0,"bed_works":true,"coordinate_scale":1.0,"effects":"minecraft:overworld","has_ceiling":false,"has_raids":true,"has_skylight":true,"height":384,"infiniburn":"#minecraft:infiniburn_overworld","logical_height":384,"min_y":-64,"monster_spawn_block_light_limit":0,"monster_spawn_light_level":{"type":"minecraft:uniform","max_inclusive":7,"min_inclusive":0},"natural":true,"piglin_safe":false,"respawn_anchor_works":false,"ultrawarm":false}"##;

/// A datapack that raises the overworld to `height` blocks (from Y -64). It has to match the
/// version that opens the world exactly: if the game can't load it, it offers Safe Mode,
/// which drops the pack and cuts the terrain off at vanilla height.
fn write_height_datapack(world: &Path, height: i32, mc: &McVersion) -> io::Result<()> {
    // The dimension schema changes between versions, so only the jar's own copy is safe,
    // except for 1.21.5 itself, whose schema the fallback is.
    let json = match (&mc.overworld_dimension, mc.data_version) {
        (Some(j), _) => j.as_str(),
        (None, DATA_VERSION_1_21_5) => OVERWORLD_FALLBACK,
        (None, _) => {
            return Err(io::Error::other(format!(
                "The terrain is taller than vanilla allows, but the overworld definition for Minecraft {} \
                 couldn't be read from its jar, so a working height datapack can't be written",
                mc.name
            )))
        }
    };
    let root = world.join("datapacks").join(PACK_NAME);
    let dir = root.join("data/minecraft/dimension_type");
    fs::create_dir_all(&dir)?;
    // Since data pack format 82, packs declare a supported range instead of one number.
    let format = if mc.pack_format >= RANGED_PACK_FORMAT {
        format!("\"min_format\": {0},\n    \"max_format\": {0}", mc.pack_format)
    } else {
        format!("\"pack_format\": {}", mc.pack_format)
    };
    fs::write(
        root.join("pack.mcmeta"),
        format!(
            "{{\n  \"pack\": {{\n    \"description\": \"Terrain Tool: overworld {} blocks tall (Y {} to {}), for Minecraft {}\",\n    {format}\n  }}\n}}\n",
            height,
            MIN_Y,
            MIN_Y + height - 1,
            mc.name
        ),
    )?;
    let edited = set_json_int(&set_json_int(json, "height", height), "logical_height", height);
    if !edited.contains(&format!("{height}")) {
        return Err(io::Error::other("couldn't set the height in the overworld definition"));
    }
    fs::write(dir.join("overworld.json"), edited)
}

/// Replaces the value of an integer field in a flat JSON object without a JSON library.
fn set_json_int(json: &str, key: &str, value: i32) -> String {
    let needle = format!("\"{key}\"");
    let Some(k) = json.find(&needle) else { return json.to_string() };
    let after = k + needle.len();
    let colon = after + json[after..].find(':').unwrap_or(0) + 1;
    let start = colon + json[colon..].find(|c: char| c == '-' || c.is_ascii_digit()).unwrap_or(0);
    let end = start + json[start..].find(|c: char| !(c == '-' || c.is_ascii_digit())).unwrap_or(json.len() - start);
    format!("{}{}{}", &json[..start], value, &json[end..])
}

/// A 64×64 shaded picture of the exported area for the world list.
fn icon_png(samples: &[(f32, f32, u8)]) -> io::Result<Vec<u8>> {
    let colours: [[f32; 3]; 13] = [
        [96.0, 150.0, 70.0],
        [128.0, 128.0, 128.0],
        [240.0, 240.0, 245.0],
        [218.0, 205.0, 160.0],
        [190.0, 110.0, 60.0],
        [140.0, 134.0, 128.0],
        [60.0, 58.0, 60.0],
        [100.0, 84.0, 64.0],
        [120.0, 96.0, 80.0],
        [110.0, 128.0, 70.0],
        [130.0, 100.0, 70.0],
        [110.0, 112.0, 112.0],
        [104.0, 110.0, 96.0],
    ];
    let mut px = vec![0u8; 64 * 64 * 4];
    for z in 0..64 {
        for x in 0..64 {
            let i = z * 64 + x;
            let (top, water, mat) = samples[i];
            let left = samples[z * 64 + x.saturating_sub(1)].0;
            let up = samples[z.saturating_sub(1) * 64 + x].0;
            let shade = (1.0 + 0.04 * ((top - left) + (top - up))).clamp(0.6, 1.4);
            let c = if water.is_finite() {
                [40.0, 90.0, 190.0]
            } else {
                let b = colours[(mat as usize).min(12)];
                [b[0] * shade, b[1] * shade, b[2] * shade]
            };
            px[i * 4..i * 4 + 4].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 64, 64);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().map_err(io::Error::other)?.write_image_data(&px).map_err(io::Error::other)?;
    }
    Ok(out)
}

/// A world folder under `saves` that doesn't exist yet, with characters Windows forbids removed.
fn unique_dir(saves: &Path, name: &str) -> (PathBuf, String) {
    let clean: String =
        name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let clean = clean.trim().trim_end_matches('.').to_string();
    let base = if clean.is_empty() { "Terrain".to_string() } else { clean };
    let mut candidate = base.clone();
    let mut k = 2;
    while saves.join(&candidate).exists() {
        candidate = format!("{base} ({k})");
        k += 1;
    }
    (saves.join(&candidate), candidate)
}

/// The newest generation this version makes ([`PlanOptions::generation`]), which new worlds get. A
/// world whose definition has a newer one was made by a later version, which makes its chunks
/// differently: it isn't generated. Raised with each change that would alter existing worlds, and
/// kept in step with the mod's `ContinentsSettings.GENERATION`. 1 brought beaches, cave biomes,
/// ravines, flooded caves, springs, sculk and the ores of each rock; 2 Vanilla Only's trees without
/// fences, continents of mixed biomes for worlds that ask for them (`mc-native`'s
/// `MIXED_GENERATION`), and the tree species of the tuner's own that a definition brings
/// (`SPECIES_GENERATION`); 3 bare rock in the biome of the snow or the ground round it.
pub const NEWEST_GENERATION: u32 = 3;

/// Which partial blocks a world holds, whether trees and plants are planted, and the highest
/// block allowed: how [`plan_tile`] plans.
#[derive(Clone, Copy)]
pub struct PlanOptions {
    /// Which partial-height blocks the world holds.
    pub partials: Partials,
    /// Whether the biomes' trees are planted, and their fallen logs laid.
    pub trees: bool,
    /// Whether the biomes' ground plants are placed (with the mod's blocks, moss on trunks and
    /// rocks too).
    pub plants: bool,
    /// The y of the world's highest block: ground and water are cut off there, and nothing is
    /// placed above it.
    pub top_limit: i32,
    /// Ores underground, from this seed (the world's), or none.
    pub ore_seed: Option<u32>,
    /// What the world's generation has, by the mod version it came in (worlds keep theirs):
    /// 0 as before mod 0.26; 1 since: beaches, the caves' own biomes, ravines, flooded caves by
    /// the sea, springs and flowing streams, glow lichen on walls, the deep dark's sculk; 2 since
    /// 1.0.1: vanilla trees without fences (a world's [`PlanOptions::vanilla`] is the style its
    /// generation makes, `flora::VanillaTrees::in_generation`).
    pub generation: u32,
    /// A world of vanilla blocks (the world's terrain `vanilla`), its trees made this way: trees
    /// of logs and leaves, the mod's plants as the vanilla ones nearest them (its ground whole
    /// blocks by `Partials::whole`). None: the mod's blocks.
    pub vanilla: Option<flora::VanillaTrees>,
}

/// How much wider than a tile its area must be generated: trees standing outside it reach in
/// (and shade its ground), nearby water outside it moistens its ground and keeps caves away.
pub fn tile_margin(o: &PlanOptions) -> i32 {
    if o.trees || o.plants {
        MAX_REACH + 2
    } else if o.ore_seed.is_some() {
        8
    } else {
        0
    }
}

/// A rectangle of whole chunks planned: every column, and the trees, fallen logs and plants
/// reaching into each chunk, sorted by height.
pub struct Tile {
    /// The chunk x of its west edge.
    pub cx0: i32,
    /// The chunk z of its north edge.
    pub cz0: i32,
    /// Its width (along x), in chunks.
    pub cw: i32,
    /// Its depth (along z), in chunks.
    pub ch: i32,
    cols: Vec<Column>,
    overlays: HashMap<(i32, i32), Vec<Overlay>>,
    /// Structures' block entity data (SNBT) and entities, by chunk, at block positions.
    marks: HashMap<(i32, i32), Vec<([i32; 3], String)>>,
    entities: HashMap<(i32, i32), Vec<([f32; 3], String, String)>>,
    ore_seed: Option<u32>,
    /// The world's generation (`PlanOptions::generation`) and sea level, for its caves.
    generation: u32,
    sea: i32,
    /// Trees standing in it (by their trunks) and plants placed in it.
    pub trees: usize,
    /// Ground plants placed in it.
    pub plants: usize,
    /// Its highest block.
    pub max_y: i32,
}

/// Plans chunks [cx0, cx0 + cw) × [cz0, cz0 + ch) from `area`, generated over them and
/// [`tile_margin`] more on every side (a caller may change it first: the game's generator lays
/// the open sea over it). Trees and plants need the continent; without one there are none.
#[allow(clippy::too_many_arguments)]
pub fn plan_tile(
    c: Option<&Continent>,
    s: &Settings,
    sea: f32,
    area: &mut Area,
    cx0: i32,
    cz0: i32,
    cw: i32,
    ch: i32,
    o: &PlanOptions,
) -> Tile {
    plan_tile_with(c, s, sea, area, cx0, cz0, cw, ch, o, &[])
}

/// [`plan_tile`] with structures: the sites touching the tile (in the area's coordinates) level
/// and clear their ground first, keep trees, plants and caves off it, and lay their blocks over
/// everything else.
#[allow(clippy::too_many_arguments)]
pub fn plan_tile_with(
    c: Option<&Continent>,
    s: &Settings,
    sea: f32,
    area: &mut Area,
    cx0: i32,
    cz0: i32,
    cw: i32,
    ch: i32,
    o: &PlanOptions,
    sites: &[&structures::plan::Site],
) -> Tile {
    // Where the tile lies (the area must cover it and its margin).
    let frame = TileFrame::new(area, cx0, cz0, cw, ch, o);
    // The order of the phases matters: each works on what the ones before it left. Structures
    // level the ground, fallen logs bed into it and needles carpet it before the columns take
    // their blocks from it. Then what stands on the columns is placed in turn, each asking what
    // is there already (a fallen log gives way to a tree's branch, a plant to both, moss to all
    // of them), and structures' blocks go over everything.
    //
    // Structures' ground first: what they level, and where nothing may grow.
    let site_flags = SiteFlags(structures_ground(area, sites));
    let planner = TilePlanner { c, s, sea, o, frame, sites, site_flags };
    let trees = planner.standing_trees(area);
    let fallen = planner.fallen_logs(area, &trees);
    // Needles carpet the ground under conifers (before the columns take their blocks).
    flora::needle_floor(area, &trees);
    let mut cols = planner.columns(area);
    planner.column_caves(area, &trees, &mut cols);
    let mut placed = Placed::on(&cols);
    planner.tree_blocks(&trees, &cols, &mut placed);
    planner.fallen_log_blocks(&fallen, &cols, &mut placed);
    planner.plant_blocks(area, &trees, &cols, &mut placed);
    planner.wall_moss_blocks(area, &trees, &cols, &mut placed);
    planner.structure_blocks(&cols, &mut placed);
    // By height, as the chunk writer reads them: blocks at one height stay in the order placed.
    for list in placed.overlays.values_mut() {
        list.sort_by_key(|b| b.y);
    }
    Tile {
        cx0,
        cz0,
        cw,
        ch,
        cols,
        overlays: placed.overlays,
        marks: placed.marks,
        entities: placed.entities,
        ore_seed: o.ore_seed,
        generation: o.generation,
        sea: sea as i32,
        trees: placed.trees,
        plants: placed.plants,
        max_y: placed.max_y,
    }
}

/// Where a tile lies: its blocks in the world, and its columns in the area generated for it
/// (the tile and [`tile_margin`] more on every side).
struct TileFrame {
    /// The block x of its west edge.
    bx0: i32,
    /// The block z of its north edge.
    bz0: i32,
    /// The block x just past its east edge.
    bx1: i32,
    /// The block z just past its south edge.
    bz1: i32,
    /// Its width (along x), in blocks.
    w: usize,
    /// Its depth (along z), in blocks.
    h: usize,
    /// How many blocks wider than the tile its area is on every side.
    m: usize,
    /// Its area's width, in blocks.
    gw: usize,
}

impl TileFrame {
    /// The frame of chunks [cx0, cx0 + cw) × [cz0, cz0 + ch) in a world planned as `o` says.
    /// Panics unless `area` covers the tile and its margin, no more and no less.
    fn new(area: &Area, cx0: i32, cz0: i32, cw: i32, ch: i32, o: &PlanOptions) -> Self {
        let (ax0, ax1) = (cx0, cx0 + cw - 1);
        let (az0, az1) = (cz0, cz0 + ch - 1);
        let (w, h) = ((cw * 16) as usize, (ch * 16) as usize);
        let margin = tile_margin(o);
        let m = margin as usize;
        let gw = w + 2 * m;
        assert!(
            area.w == gw && area.h == h + 2 * m && area.x0 == ax0 * 16 - margin && area.z0 == az0 * 16 - margin,
            "the area must cover the tile and its margin"
        );
        Self { bx0: ax0 * 16, bz0: az0 * 16, bx1: (ax1 + 1) * 16, bz1: (az1 + 1) * 16, w, h, m, gw }
    }

    /// The index in the area of the tile's column (x, z), counted from the tile's own corner.
    fn area_index(&self, x: usize, z: usize) -> usize {
        (z + self.m) * self.gw + x + self.m
    }
}

/// What the structures touching a tile keep off its columns: each column's flags
/// (`structures::plan`'s, as [`structures_ground`] gives them), by block (x, z).
struct SiteFlags(HashMap<(i32, i32), u8>);

impl SiteFlags {
    /// Column (x, z)'s flags: none where no structure touches it.
    fn at(&self, x: i32, z: i32) -> u8 {
        self.0.get(&(x, z)).copied().unwrap_or(0)
    }

    /// Whether no structure touches any column.
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What stands on a tile's ground, as the phases of planning it place it: the blocks of its
/// trees, fallen logs, plants and structures, and what the tile reports of them.
struct Placed {
    /// Each chunk's blocks, in the order placed.
    overlays: HashMap<(i32, i32), Vec<Overlay>>,
    /// Structures' block entity data (SNBT), by chunk, at block positions.
    marks: HashMap<(i32, i32), Vec<([i32; 3], String)>>,
    /// Structures' entities, by chunk.
    entities: HashMap<(i32, i32), Vec<([f32; 3], String, String)>>,
    /// Trees whose trunks stand in the tile.
    trees: usize,
    /// Ground plants placed in the tile.
    plants: usize,
    /// How high the tile reaches: the y above its highest ground or water, or the y of the
    /// highest block of a tree, a fallen log or a structure if that is higher.
    max_y: i32,
}

impl Placed {
    /// Nothing placed yet on `cols`: the tile reaches as high as their ground and water.
    fn on(cols: &[Column]) -> Self {
        let max_y = MIN_Y.max(cols.iter().map(|c| c.full.max(c.water_top)).max().unwrap_or(MIN_Y));
        Self { overlays: HashMap::new(), marks: HashMap::new(), entities: HashMap::new(), trees: 0, plants: 0, max_y }
    }
}

/// What every phase of planning a tile reads and none changes: the land the tile is on, how the
/// world is planned, where the tile lies and its structures. Each phase is a method,
/// [`plan_tile_with`] calls them in order, and what a phase changes (the area, the columns, what
/// is placed) is handed to it.
struct TilePlanner<'a> {
    /// The continent the tile is on, if it is on one: trees and plants need it.
    c: Option<&'a Continent>,
    /// The settings the continent is built from.
    s: &'a Settings,
    /// The sea's level.
    sea: f32,
    /// How the world is planned.
    o: &'a PlanOptions,
    /// Where the tile lies.
    frame: TileFrame,
    /// The structures touching the tile, in the area's coordinates.
    sites: &'a [&'a structures::plan::Site],
    /// What those structures keep off each column.
    site_flags: SiteFlags,
}

impl TilePlanner<'_> {
    /// The trees standing on `area`: the biomes', if the world plants trees and the tile is on a
    /// continent, less those standing where a structure keeps trees off.
    fn standing_trees(&self, area: &Area) -> Vec<flora::PlacedTree> {
        let mut trees = match self.c {
            Some(c) if self.o.trees => flora::plant(c, self.s, area),
            _ => Vec::new(),
        };
        if !self.site_flags.is_empty() {
            trees.retain(|t| self.site_flags.at(t.x, t.z) & structures::plan::NO_TREES == 0);
        }
        trees
    }

    /// The logs fallen among `trees`, if the world plants trees and the tile is on a continent,
    /// less those lying where a structure keeps trees off. Laying them beds each into `area`'s
    /// ground (see `flora::deadwood`).
    fn fallen_logs(&self, area: &mut Area, trees: &[flora::PlacedTree]) -> Vec<flora::FallenLog> {
        // Fallen trees on the forest floor.
        let mut fallen = match self.c {
            Some(c) if self.o.trees => flora::deadwood(c, self.s, area, trees),
            _ => Vec::new(),
        };
        if !self.site_flags.is_empty() {
            fallen.retain(|l| l.cells().all(|(x, z)| self.site_flags.at(x, z) & structures::plan::NO_TREES == 0));
        }
        fallen
    }

    /// The tile's columns, z then x, cut from `area`'s ground as the phases before left it.
    fn columns(&self, area: &Area) -> Vec<Column> {
        let TileFrame { w, h, .. } = self.frame;
        let o = self.o;
        (0..w * h)
            .map(|i| {
                plan_column(area, self.frame.area_index(i % w, i / w), self.sea, o.top_limit, o.partials, o.generation)
            })
            .collect()
    }

    /// Gives the columns their caves, if the world has ores (`PlanOptions::ore_seed`; without
    /// them it has no caves either): each column's kinds of caves and how high they may reach
    /// (see [`cave_tops`]; the trunks of `trees` keep cave mouths away), which of them the sea
    /// floods (on a continent, in worlds from mod 0.26), and none under ground a structure keeps
    /// caves off.
    fn column_caves(&self, area: &Area, trees: &[flora::PlacedTree], cols: &mut [Column]) {
        if self.o.ore_seed.is_none() {
            return;
        }
        let (c, s) = (self.c, self.s);
        let TileFrame { bx0, bz0, w, h, m, .. } = self.frame;
        let trunks: Vec<(i32, i32)> = trees.iter().map(|t| (t.x, t.z)).collect();
        // Each region's biome's caves (the open sea's are the defaults).
        let rules: Vec<caves::CaveCol> =
            c.map(|c| c.region_biomes(s).iter().map(|b| caves::CaveCol::of(&b.caves)).collect()).unwrap_or_default();
        let cave_at = |x: i32, z: i32| match (c, rules.len()) {
            (_, 0) => caves::CaveCol::NONE,
            (Some(c), n) if n > 1 => rules[c.region_at(x as f32, z as f32).min(n - 1)],
            _ => rules[0],
        };
        cave_tops(area, w, h, m, cols, &trunks, &cave_at);
        if let (Some(c), true) = (c, self.o.generation >= 1) {
            sea_flooding(c, &self.frame, cols);
        }
        if !self.site_flags.is_empty() {
            for (i, col) in cols.iter_mut().enumerate() {
                let (x, z) = (bx0 + (i % w) as i32, bz0 + (i / w) as i32);
                if self.site_flags.at(x, z) & structures::plan::NO_CAVES != 0 {
                    col.cave_top = MIN_Y;
                }
            }
        }
    }

    /// Lays the blocks of `trees` that reach into the tile (those standing in its margin reach
    /// in too) and counts the trees whose trunks stand in it: trees of the mod's branch and
    /// foliage blocks, or of logs and leaves in a world of vanilla blocks.
    fn tree_blocks(&self, trees: &[flora::PlacedTree], cols: &[Column], placed: &mut Placed) {
        let TileFrame { bx0, bz0, bx1, bz1, .. } = self.frame;
        // The trees reaching into this region, by chunk.
        for t in trees {
            if (bx0..bx1).contains(&t.x) && (bz0..bz1).contains(&t.z) {
                placed.trees += 1;
            }
            match self.o.vanilla {
                Some(style) => self.vanilla_tree_blocks(t, style, cols, placed),
                None => self.mod_tree_blocks(t, cols, placed),
            }
        }
    }

    /// Lays tree `t` as a world of vanilla blocks has it (logs and leaves, its branches made in
    /// `style`): the blocks of it that are in the tile and no higher than the world's top (wood
    /// standing in water takes the water's place, the trunk's buried base the ground's), and a
    /// cacao's pods.
    fn vanilla_tree_blocks(
        &self,
        t: &flora::PlacedTree,
        style: flora::VanillaTrees,
        cols: &[Column],
        placed: &mut Placed,
    ) {
        let TileFrame { bx0, bz0, bx1, bz1, w, .. } = self.frame;
        let top_limit = self.o.top_limit;
        let wood = WOODS.iter().position(|w| *w == t.wood).unwrap_or(0);
        let (vw, vl) = (blocks::VANILLA_WOOD_OF[wood], blocks::vanilla_leaf(t.leaf));
        let voxels = t.vanilla_voxels(style);
        for &(p, b) in &voxels {
            if !(bx0..bx1).contains(&p[0]) || !(bz0..bz1).contains(&p[2]) || p[1] > top_limit {
                continue;
            }
            let col = &cols[(p[2] - bz0) as usize * w + (p[0] - bx0) as usize];
            let in_water = p[1] >= t.y && p[1] < col.water_top;
            let state = match b {
                VBlock::Log(axis) => State::vanilla_log(vw, axis),
                VBlock::Bark => State::vanilla_bark(vw),
                VBlock::Fence(faces) => State::vanilla_fence(blocks::VANILLA_FENCE_OF[vw], faces, in_water),
                VBlock::Leaves(d) => State::vanilla_leaves(vl, d),
                VBlock::Roots => State::vanilla_roots(in_water),
                VBlock::Cactus => State::plant(
                    builtin_plants().iter().position(|q| q.id == "cactus").unwrap_or(0),
                    false,
                    false,
                    1,
                    0,
                ),
                VBlock::Sand => Block::Sand.into(),
            };
            placed.max_y = placed.max_y.max(p[1]);
            let kind = match b {
                VBlock::Leaves(_) => Kind::Foliage,
                _ if in_water => Kind::Submerged,
                _ if p[1] < t.y && p[0] == t.x && p[2] == t.z => Kind::Root,
                _ => Kind::Wood,
            };
            placed.overlays.entry((p[0] >> 4, p[2] >> 4)).or_default().push(Overlay {
                x: (p[0] & 15) as u8,
                z: (p[2] & 15) as u8,
                y: p[1],
                state,
                kind,
            });
        }
        if t.cocoa {
            cocoa_pods(
                t,
                voxels.iter().filter(|(_, b)| !matches!(b, VBlock::Leaves(_))).map(|(p, _)| *p),
                voxels.iter().map(|(p, _)| *p),
                [bx0, bz0, bx1, bz1],
                &mut placed.overlays,
            );
        }
    }

    /// Lays tree `t` in the mod's blocks (branches, logs and foliage): the blocks of it that are
    /// in the tile and no higher than the world's top (wood standing in water takes the water's
    /// place, the trunk's buried base the ground's, though not the top block of whole-block
    /// ground), and a cacao's pods.
    fn mod_tree_blocks(&self, t: &flora::PlacedTree, cols: &[Column], placed: &mut Placed) {
        let TileFrame { bx0, bz0, bx1, bz1, w, .. } = self.frame;
        let (top_limit, partials) = (self.o.top_limit, self.o.partials);
        let wood = WOODS.iter().position(|w| *w == t.wood).unwrap_or(0);
        let leaf = LEAVES.iter().position(|l| *l == t.leaf).unwrap_or(0);
        for (p, v) in t.voxels() {
            if !(bx0..bx1).contains(&p[0]) || !(bz0..bz1).contains(&p[2]) || p[1] > top_limit {
                continue;
            }
            // Mangrove roots standing in water hold it (waterlogged, in the water's place).
            let col = &cols[(p[2] - bz0) as usize * w + (p[0] - bx0) as usize];
            let in_water = p[1] >= t.y && p[1] < col.water_top;
            let drowned = matches!(v, Voxel::Wood { .. }) && t.wood == WET_WOOD && in_water;
            let state = match v {
                Voxel::Wood { thickness, conn, diag } if drowned => State::branch_wet(thickness, conn, diag),
                Voxel::Wood { thickness, conn, diag } => State::branch(wood, thickness, conn, diag),
                Voxel::Log => State::log(wood),
                Voxel::Leaves { distance, facing } => State::foliage(leaf, distance, t.tone, facing),
                Voxel::Cactus { conn, thin } => State::saguaro(conn, thin),
            };
            placed.max_y = placed.max_y.max(p[1]);
            // On whole-block ground (blocky terrain) a trunk stands on the ground's top block:
            // a thin trunk through it would leave a pit round its foot.
            if partials.whole && p[1] == col.full - 1 && p[1] < t.y && p[0] == t.x && p[2] == t.z {
                continue;
            }
            let kind = match v {
                Voxel::Leaves { .. } => Kind::Foliage,
                _ if drowned => Kind::Submerged,
                // Other trees standing in water (swamp cypresses) put their wood in its place.
                Voxel::Wood { .. } | Voxel::Log if in_water => Kind::Submerged,
                // Only the trunk sinks into the ground; branches below the base (downhill) don't.
                _ if p[1] < t.y && p[0] == t.x && p[2] == t.z => Kind::Root,
                _ => Kind::Wood,
            };
            let b = Overlay { x: (p[0] & 15) as u8, z: (p[2] & 15) as u8, y: p[1], state, kind };
            placed.overlays.entry((p[0] >> 4, p[2] >> 4)).or_default().push(b);
        }
        if t.cocoa {
            cocoa_pods(
                t,
                t.voxels().filter(|(_, v)| !matches!(v, Voxel::Leaves { .. })).map(|(p, _)| p),
                t.voxels().map(|(p, _)| p),
                [bx0, bz0, bx1, bz1],
                &mut placed.overlays,
            );
        }
    }

    /// Lays the logs `fallen` on the tile's ground, each block of a log where the ground is dry,
    /// under the world's top and not taken by a tree, and what grows on top of it (a mushroom, a
    /// seedling, or moss in a world of vanilla blocks).
    fn fallen_log_blocks(&self, fallen: &[flora::FallenLog], cols: &[Column], placed: &mut Placed) {
        let TileFrame { bx0, bz0, bx1, bz1, w, .. } = self.frame;
        let (o, top_limit) = (self.o, self.o.top_limit);
        // Fallen logs lie on the ground as plants stand on it: on top of a layer, if there is one,
        // with now and then a mushroom on them.
        let mushroom = builtin_plants().iter().position(|p| p.id == "brown_mushroom");
        let seedling = builtin_plants().iter().position(|p| p.id == "seedling");
        for log in fallen {
            let wood = WOODS.iter().position(|w| *w == log.wood).unwrap_or(0);
            for (d, (bx, bz)) in log.cells().enumerate() {
                if !(bx0..bx1).contains(&bx) || !(bz0..bz1).contains(&bz) {
                    continue;
                }
                let col = &cols[(bz - bz0) as usize * w + (bx - bx0) as usize];
                let y = col.full + (col.cap != State::AIR) as i32;
                if col.water_top > col.full || y + 1 > top_limit {
                    continue;
                }
                let (lx, lz) = ((bx & 15) as u8, (bz & 15) as u8);
                let list = placed.overlays.entry((bx >> 4, bz >> 4)).or_default();
                // Under a tree's low branch the log gives way.
                if list.iter().any(|o| o.x == lx && o.z == lz && o.y == y) {
                    continue;
                }
                let mossy = log.moss >> d & 1 == 1;
                // In a world of vanilla blocks a log on its side, moss on top of it where it's mossy
                // (as vanilla's fallen trees have) and where a seedling would have been.
                let state = if o.vanilla.is_some() {
                    State::vanilla_log(blocks::VANILLA_WOOD_OF[wood], if log.along_z { 2 } else { 1 })
                } else {
                    State::fallen(wood, log.along_z, log.half, mossy)
                };
                list.push(Overlay { x: lx, z: lz, y, state, kind: Kind::Wood });
                placed.max_y = placed.max_y.max(y);
                let on_top = if log.mushrooms >> d & 1 == 1 {
                    mushroom.map(|m| State::plant(m, false, false, 1, 0))
                } else if o.vanilla.is_some() && (mossy || log.seedlings >> d & 1 == 1) {
                    Some(Block::MossCarpet.into())
                } else if log.seedlings >> d & 1 == 1 {
                    seedling.map(|m| State::plant(m, false, false, 1, 0))
                } else {
                    None
                };
                if let Some(state) = on_top.filter(|_| y + 2 <= top_limit) {
                    if !list.iter().any(|o| o.x == lx && o.z == lz && o.y == y + 1) {
                        list.push(Overlay { x: lx, z: lz, y: y + 1, state, kind: Kind::Plant });
                    }
                }
            }
        }
    }

    /// Places the biomes' ground plants on the tile's own columns and counts them, if the world
    /// has plants and the tile is on a continent: the plant `flora::ground_cover_within` gives
    /// each column of `area` under `trees`, except where a structure keeps plants off or the
    /// plant has no place among what is placed already (see `place_plant`).
    fn plant_blocks(&self, area: &Area, trees: &[flora::PlacedTree], cols: &[Column], placed: &mut Placed) {
        let Some(c) = self.c.filter(|_| self.o.plants) else { return };
        let TileFrame { bx0, bz0, w, h, m, .. } = self.frame;
        // Only the tile's own columns: its margin's are its neighbours'.
        let cover = flora::ground_cover_within(c, self.s, area, trees, [m, m, m + w, m + h]);
        // What each column holds so far. A column has one plant at most, which asks only about
        // its own column before adding to it, so what plants add needn't be in it.
        let held = ByColumn::new(&placed.overlays, bx0, bz0, w, h);
        for z in 0..h {
            for x in 0..w {
                let Some(g) = cover[self.frame.area_index(x, z)] else { continue };
                if self.site_flags.at(bx0 + x as i32, bz0 + z as i32) & structures::plan::NO_PLANTS != 0 {
                    continue;
                }
                if self.place_plant(g, x, z, cols, &held, &mut placed.overlays) {
                    placed.plants += 1;
                }
            }
        }
    }

    /// A plant's part as the world has it: in a world of vanilla blocks, the vanilla plant
    /// standing in for one of the mod's (or none).
    fn plant_part(&self, plant: usize, upper: bool, wet: bool, amount: u8, facing: u8) -> Option<State> {
        if self.o.vanilla.is_some() {
            blocks::vanilla_plant(plant, upper, wet, amount, facing)
        } else {
            Some(State::plant(plant, upper, wet, amount, facing))
        }
    }

    /// Places plant `g` on the tile's column (x, z) of `cols`, if it has a place there: ground
    /// or water that suits its form (see `plant_foot`), room under the world's top, and none of
    /// what the column holds already (`held`: trees and fallen logs) where it would stand. Adds
    /// its blocks to its chunk's list in `overlays` and returns whether it was placed.
    fn place_plant(
        &self,
        g: flora::GroundPlant,
        x: usize,
        z: usize,
        cols: &[Column],
        held: &ByColumn,
        overlays: &mut HashMap<(i32, i32), Vec<Overlay>>,
    ) -> bool {
        let TileFrame { bx0, bz0, w, h, .. } = self.frame;
        let top_limit = self.o.top_limit;
        let vanilla = self.o.vanilla.is_some();
        let col = &cols[z * w + x];
        let p = &builtin_plants()[g.plant as usize];
        let wet = col.water_top > col.full;
        let Some(y) = plant_foot(p.form, col) else { return false };
        if y + 1 > top_limit {
            return false;
        }
        let (bx, bz) = (bx0 + x as i32, bz0 + z as i32);
        let list = overlays.entry((bx >> 4, bz >> 4)).or_default();
        let at_xz =
            |y: i32, state: State, kind: Kind| Overlay { x: (bx & 15) as u8, z: (bz & 15) as u8, y, state, kind };
        let here = held.at(bx, bz);
        // Not on a tree: a low branch or trunk may have taken the ground's top block.
        if here.iter().any(|&(oy, k)| k != Kind::Plant && (oy == y - 1 || oy == y)) {
            return false;
        }
        if p.form == PlantForm::Column {
            // A stack, and maybe its flower: all of it clear of trees and in the world.
            let tall = g.amount.max(1) as i32;
            let top = g.facing & 1 == 1;
            let n = tall + top as i32;
            if y + n > top_limit || here.iter().any(|&(oy, k)| k != Kind::Plant && (y..y + n).contains(&oy)) {
                return false;
            }
            for k in 0..tall {
                list.push(at_xz(y + k, State::plant(g.plant as usize, false, false, 1, 0), Kind::Plant));
            }
            if top {
                list.push(at_xz(y + tall, State::plant(g.plant as usize, true, false, 1, 0), Kind::Plant));
            }
            return true;
        }
        if p.form == PlantForm::Kelp {
            // Up from the bed, its top a block under the surface: shorter in shallow water.
            let tall = (g.amount.max(1) as i32).min(col.water_top - col.full - 2).max(1);
            if here.iter().any(|&(oy, k)| k != Kind::Plant && k != Kind::Submerged && (y..=y + tall).contains(&oy)) {
                return false;
            }
            for k in 0..tall {
                list.push(at_xz(y + k, State::plant(g.plant as usize, false, false, 1, 0), Kind::Submerged));
            }
            list.push(at_xz(y + tall, State::plant(g.plant as usize, true, false, 1, 0), Kind::Submerged));
            return true;
        }
        if p.form == PlantForm::SubmergedTall {
            if here.iter().any(|&(oy, k)| k != Kind::Plant && (oy == y || oy == y + 1)) {
                return false;
            }
            list.push(at_xz(y + 1, State::plant(g.plant as usize, true, false, 1, 0), Kind::Submerged));
            list.push(at_xz(y, State::plant(g.plant as usize, false, false, 1, 0), Kind::Submerged));
            return true;
        }
        if p.form == PlantForm::Submerged {
            list.push(at_xz(y, State::plant(g.plant as usize, false, false, 1, 0), Kind::Submerged));
            return true;
        }
        let Some(lower) = self.plant_part(g.plant as usize, false, wet, g.amount, g.facing) else { return false };
        if vanilla && blocks::vanilla_crop(g.plant as usize) {
            // A wild crop ripe on its own block of farmland (crops stand on nothing else).
            if wet || here.iter().any(|&(oy, k)| k != Kind::Plant && oy == y - 1) {
                return false;
            }
            list.push(at_xz(y - 1, State::vanilla_single("minecraft:farmland", ""), Kind::Root));
        }
        if vanilla
            && lower == State::vanilla_single("minecraft:sugar_cane", "")
            && !water_beside(cols, w, h, x, z, y - 1)
        {
            // Sugar cane stands only with water beside the block it grows from.
            return false;
        }
        if matches!(p.form, PlantForm::Double | PlantForm::Emergent) {
            // Both halves or neither: skip it where a tree takes either block.
            let blocked = here.iter().any(|&(oy, k)| k != Kind::Plant && (oy == y || oy == y + 1));
            if blocked {
                return false;
            }
            if let Some(upper) = self.plant_part(g.plant as usize, true, wet, 1, 0) {
                list.push(at_xz(y + 1, upper, Kind::Plant));
            }
        }
        let kind = if wet && p.form == PlantForm::Emergent { Kind::Submerged } else { Kind::Plant };
        list.push(at_xz(y, lower, kind));
        true
    }

    /// Lays moss on walls, in a world of the mod's blocks that has plants, on a continent: each
    /// cell `flora::wall_moss` gives for `area` and `trees` that is in the tile, under the
    /// world's top, above the ground and out of the water, where no structure keeps plants off
    /// and nothing is placed already.
    fn wall_moss_blocks(&self, area: &Area, trees: &[flora::PlacedTree], cols: &[Column], placed: &mut Placed) {
        // Moss on the shady sides of trunks and rocks in damp woods, where nothing else grows
        // (vanilla has no moss on walls).
        let Some(c) = self.c.filter(|_| self.o.plants && self.o.vanilla.is_none()) else { return };
        let TileFrame { bx0, bz0, bx1, bz1, w, .. } = self.frame;
        let top_limit = self.o.top_limit;
        for m in flora::wall_moss(c, self.s, area, trees) {
            if !(bx0..bx1).contains(&m.x)
                || !(bz0..bz1).contains(&m.z)
                || m.y + 1 > top_limit
                || self.site_flags.at(m.x, m.z) & structures::plan::NO_PLANTS != 0
            {
                continue;
            }
            let col = &cols[(m.z - bz0) as usize * w + (m.x - bx0) as usize];
            if m.y < col.full + (col.cap != State::AIR) as i32 || (col.water_top > col.full && m.y < col.water_top) {
                continue;
            }
            let (lx, lz) = ((m.x & 15) as u8, (m.z & 15) as u8);
            let list = placed.overlays.entry((m.x >> 4, m.z >> 4)).or_default();
            if !list.iter().any(|o| o.x == lx && o.z == lz && o.y == m.y) {
                list.push(Overlay { x: lx, z: lz, y: m.y, state: State::wall_moss(m.faces), kind: Kind::Plant });
            }
        }
    }

    /// Lays the structures' blocks that are in the tile over everything placed so far, and
    /// gathers their block entity data and their entities by chunk: each site's loose blocks,
    /// its pieces' templates, and what carries those down to the tile's ground in `cols` (see
    /// `piece_footing`).
    fn structure_blocks(&self, cols: &[Column], placed: &mut Placed) {
        // Structures' blocks over everything: their loose blocks, their templates', and what
        // carries those down to the ground.
        if self.sites.is_empty() {
            return;
        }
        let TileFrame { bx0, bz0, bx1, bz1, .. } = self.frame;
        let top_limit = self.o.top_limit;
        let lib = structures::library();
        let mut blocks: Vec<([i32; 3], State)> = Vec::new();
        let mut ms = Vec::new();
        let mut es = Vec::new();
        for site in self.sites {
            for (p, st) in &site.blocks {
                if (bx0..bx1).contains(&p[0]) && (bz0..bz1).contains(&p[2]) {
                    blocks.push((*p, *st));
                }
            }
            for piece in &site.pieces {
                structures::piece_blocks(lib, piece, bx0, bz0, bx1, bz1, &mut blocks);
                structures::piece_marks(lib, piece, bx0, bz0, bx1, bz1, &mut ms, &mut es);
                self.piece_footing(lib, piece, cols, &mut blocks);
            }
            for (p, id, nbt) in &site.entities {
                if (bx0 as f32..bx1 as f32).contains(&p[0]) && (bz0 as f32..bz1 as f32).contains(&p[2]) {
                    es.push((*p, id.clone(), nbt.clone()));
                }
            }
        }
        for (p, st) in blocks {
            if p[1] > top_limit || p[1] < MIN_Y {
                continue;
            }
            placed.max_y = placed.max_y.max(p[1]);
            placed.overlays.entry((p[0] >> 4, p[2] >> 4)).or_default().push(Overlay {
                x: (p[0] & 15) as u8,
                z: (p[2] & 15) as u8,
                y: p[1],
                state: st,
                kind: Kind::Build,
            });
        }
        for (p, nbt) in ms {
            placed.marks.entry((p[0] >> 4, p[2] >> 4)).or_default().push((p, nbt));
        }
        for (p, id, nbt) in es {
            placed
                .entities
                .entry(((p[0].floor() as i32) >> 4, (p[2].floor() as i32) >> 4))
                .or_default()
                .push((p, id, nbt));
        }
    }

    /// What carries `piece` down to the ground, added to `blocks`: in each of its columns in the
    /// tile, from the ground of `cols` up to its template's lowest block there, the pile the
    /// template gives that column, or else the template's foundation where that lowest block is
    /// no higher than the piece's feet.
    fn piece_footing(
        &self,
        lib: &structures::Library,
        piece: &structures::Piece,
        cols: &[Column],
        blocks: &mut Vec<([i32; 3], State)>,
    ) {
        let TileFrame { bx0, bz0, bx1, bz1, w, .. } = self.frame;
        // Foundations and piles down to the ground.
        let t = &lib.templates[piece.t as usize];
        let pb = piece.bounds(t);
        if pb[2] < bx0 || pb[0] >= bx1 || pb[3] < bz0 || pb[1] >= bz1 {
            return;
        }
        for wz in pb[1].max(bz0)..=pb[3].min(bz1 - 1) {
            for wx in pb[0].max(bx0)..=pb[2].min(bx1 - 1) {
                let (lx, lz) = piece.local(wx, wz);
                let col = &cols[(wz - bz0) as usize * w + (wx - bx0) as usize];
                if let Some(&(_, pile)) = t.piles.iter().find(|(c, _)| c[0] == lx && c[1] == lz) {
                    let low = t.lowest(lx, lz).unwrap_or(0) + piece.at[1];
                    for y in col.full..low {
                        blocks.push(([wx, y, wz], lib.state(pile, piece.rot)));
                    }
                    continue;
                }
                let (Some(f), Some(low)) = (t.foundation, t.lowest(lx, lz)) else { continue };
                if low > 0 {
                    continue;
                }
                let low = low + piece.at[1];
                for y in col.full..low {
                    blocks.push(([wx, y, wz], lib.state(f, 0)));
                }
            }
        }
    }
}

/// Marks which of the tile's columns have their caves flooded by the sea, by how far inland of
/// continent `c`'s coast each is (worlds from mod 0.26): flooded, kept out of as rock round the
/// flooded, or dry (see `Column::flood`).
fn sea_flooding(c: &Continent, frame: &TileFrame, cols: &mut [Column]) {
    let TileFrame { bx0, bz0, w, .. } = *frame;
    // Caves under the sea's level flooded within 40 blocks of the coast (and under the
    // sea), a band of rock 6 blocks wide round them (the coast's distance eased between
    // cells, so the band is never skipped).
    let n = c.n as i64;
    let at = |x: i64, z: i64| c.coast_signed[(z.clamp(0, n - 1) * n + x.clamp(0, n - 1)) as usize];
    for (i, col) in cols.iter_mut().enumerate() {
        let (x, z) = (bx0 as f32 + (i % w) as f32 + 0.5, bz0 as f32 + (i / w) as f32 + 0.5);
        let (gx, gz) = (x / c.cell - 0.5, z / c.cell - 0.5);
        let (ix, iz) = (gx.floor() as i64, gz.floor() as i64);
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let top = at(ix, iz) + (at(ix + 1, iz) - at(ix, iz)) * fx;
        let bottom = at(ix, iz + 1) + (at(ix + 1, iz + 1) - at(ix, iz + 1)) * fx;
        let inland = top + (bottom - top) * fz;
        col.flood = if inland < 40.0 {
            1
        } else if inland < 46.0 {
            2
        } else {
            0
        };
    }
}

/// The y a plant of form `form` stands at in column `col`, or none where the column has no
/// place for it (water for a plant of dry ground, no water or too little for one of the water,
/// ice over one that reaches the surface).
fn plant_foot(form: PlantForm, col: &Column) -> Option<i32> {
    // On the ground (resting on a layer, if there is one), on the water, or (reeds)
    // rooted under a block of water and standing out of it.
    let wet = col.water_top > col.full;
    let y = match form {
        PlantForm::Floating if wet && !col.ice => col.water_top,
        PlantForm::Floating => return None,
        // On the bed, under the water (both halves of a tall one).
        PlantForm::Submerged if wet && col.water_top - col.full >= 1 => col.full,
        PlantForm::SubmergedTall if wet && col.water_top - col.full >= 2 => col.full,
        PlantForm::Kelp if wet && !col.ice && col.water_top - col.full >= 3 => col.full,
        PlantForm::Submerged | PlantForm::SubmergedTall | PlantForm::Kelp => return None,
        PlantForm::Emergent if wet && (col.water_top - col.full != 1 || col.ice) => return None,
        _ if wet && form != PlantForm::Emergent => return None,
        _ if col.cap != State::AIR => col.full + 1,
        _ => col.full,
    };
    Some(y)
}

/// Ripe cocoa pods on a cacao's lower trunk (its wood at `wood`, everything of it at `taken`),
/// now and then on each side, in the open beside it, within the tile's blocks `b`.
fn cocoa_pods(
    t: &flora::PlacedTree,
    wood: impl Iterator<Item = [i32; 3]>,
    taken: impl Iterator<Item = [i32; 3]>,
    b: [i32; 4],
    overlays: &mut HashMap<(i32, i32), Vec<Overlay>>,
) {
    let trunk: std::collections::HashSet<i32> = wood.filter(|p| p[0] == t.x && p[2] == t.z).map(|p| p[1]).collect();
    let taken: std::collections::HashSet<[i32; 3]> = taken.collect();
    let [bx0, bz0, bx1, bz1] = b;
    for y in t.y + 1..t.y + 5 {
        if !trunk.contains(&y) {
            continue;
        }
        for (k, (dx, dz)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
            let (px, pz) = (t.x + dx, t.z + dz);
            if hash01(px, pz + y * 7919, 0xC0C0A) >= 0.22
                || taken.contains(&[px, y, pz])
                || !(bx0..bx1).contains(&px)
                || !(bz0..bz1).contains(&pz)
            {
                continue;
            }
            // Facing the trunk: a pod north of it faces south.
            let state = State::from([Block::CocoaSouth, Block::CocoaWest, Block::CocoaNorth, Block::CocoaEast][k]);
            overlays.entry((px >> 4, pz >> 4)).or_default().push(Overlay {
                x: (px & 15) as u8,
                z: (pz & 15) as u8,
                y,
                state,
                kind: Kind::Foliage,
            });
        }
    }
}

/// Whether column (x, z) of a tile's `cols` (w × h) has water beside it at height `y` (a block
/// east, west, north or south holding water there); none beyond the tile's edge.
fn water_beside(cols: &[Column], w: usize, h: usize, x: usize, z: usize, y: i32) -> bool {
    [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
        let (nx, nz) = (x as i32 + dx, z as i32 + dz);
        if nx < 0 || nz < 0 || nx >= w as i32 || nz >= h as i32 {
            return false;
        }
        let c = &cols[nz as usize * w + nx as usize];
        y >= c.full && y < c.water_top
    })
}

/// What the overlays placed so far hold in each column of a tile (their heights and kinds, in
/// the order placed), to ask about one column without searching its chunk's whole list.
struct ByColumn {
    start: Vec<u32>,
    held: Vec<(i32, Kind)>,
    x0: i32,
    z0: i32,
    w: usize,
    h: usize,
}

impl ByColumn {
    fn new(overlays: &HashMap<(i32, i32), Vec<Overlay>>, x0: i32, z0: i32, w: usize, h: usize) -> Self {
        let column = |cx: i32, cz: i32, o: &Overlay| {
            let (x, z) = (cx * 16 + o.x as i32 - x0, cz * 16 + o.z as i32 - z0);
            ((0..w as i32).contains(&x) && (0..h as i32).contains(&z)).then(|| z as usize * w + x as usize)
        };
        let mut start = vec![0u32; w * h + 1];
        for (&(cx, cz), list) in overlays {
            for o in list {
                if let Some(i) = column(cx, cz, o) {
                    start[i + 1] += 1;
                }
            }
        }
        for i in 0..w * h {
            start[i + 1] += start[i];
        }
        let mut next = start.clone();
        let mut held = vec![(0, Kind::Plant); start[w * h] as usize];
        for (&(cx, cz), list) in overlays {
            for o in list {
                if let Some(i) = column(cx, cz, o) {
                    held[next[i] as usize] = (o.y, o.kind);
                    next[i] += 1;
                }
            }
        }
        Self { start, held, x0, z0, w, h }
    }

    /// Column (x, z)'s (world blocks), none outside the tile.
    fn at(&self, x: i32, z: i32) -> &[(i32, Kind)] {
        let (x, z) = (x - self.x0, z - self.z0);
        if !(0..self.w as i32).contains(&x) || !(0..self.h as i32).contains(&z) {
            return &[];
        }
        let i = z as usize * self.w + x as usize;
        &self.held[self.start[i] as usize..self.start[i + 1] as usize]
    }
}

/// Applies the sites' ground to the area (their levelled heights, the water they dry) and
/// returns each column's flags (trees, plants and caves kept off it).
fn structures_ground(area: &mut Area, sites: &[&structures::plan::Site]) -> HashMap<(i32, i32), u8> {
    use structures::plan::{BARE, DRY, MOVED, SOIL};
    let mut flags = HashMap::new();
    // The land's soil round about: the commonest soft surface of the area (for terraces and
    // lawns levelled over bare rock).
    let mut soil: Option<u8> = None;
    let bare = |m: u8| {
        matches!(
            Material::from_u8(m),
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
                | Material::Sandstone
                | Material::Gravel
        )
    };
    let (x0, z0) = (area.x0, area.z0);
    let (x1, z1) = (x0 + area.w as i32 - 1, z0 + area.h as i32 - 1);
    for site in sites {
        if !site.touches(x0, z0, x1, z1) {
            continue;
        }
        for (&(x, z), g) in &site.ground {
            if x < x0 || z < z0 || x > x1 || z > z1 {
                continue;
            }
            let k = (z - z0) as usize * area.w + (x - x0) as usize;
            if g.flags & MOVED != 0 {
                area.top[k] = g.top;
                if g.flags & DRY != 0 || (!area.water[k].is_nan() && area.water[k] <= g.top) {
                    area.water[k] = f32::NAN;
                }
            }
            if g.flags & SOIL != 0 && bare(area.mat[k]) {
                let m = *soil.get_or_insert_with(|| {
                    let mut count = [0usize; 32];
                    for &m in &area.mat {
                        if !bare(m) && (m as usize) < count.len() {
                            count[m as usize] += 1;
                        }
                    }
                    let (best, n) =
                        count.iter().enumerate().max_by_key(|(_, n)| **n).map(|(i, n)| (i as u8, *n)).unwrap_or((0, 0));
                    if n > 0 {
                        best
                    } else {
                        Material::CoarseDirt as u8
                    }
                });
                area.mat[k] = m;
                area.soil[k] = area.soil[k].max(2);
            }
            if g.flags & BARE != 0 && g.flags & SOIL == 0 {
                area.soil[k] = 0;
            }
            *flags.entry((x, z)).or_insert(0) |= g.flags;
        }
    }
    flags
}

impl Tile {
    /// Chunk (cx, cz)'s caves.
    fn chunk_caves(&self, cx: i32, cz: i32, cols: &[Column; 256]) -> caves::CaveMask {
        let kinds = caves::Kinds { generation: self.generation, sea: self.sea };
        self.ore_seed.map_or_else(caves::CaveMask::none, |seed| caves::chunk_caves(cx, cz, cols, seed, kinds))
    }

    /// Chunk (cx, cz)'s ores and pockets of other rock, below its highest block.
    fn chunk_ores(&self, cx: i32, cz: i32, cols: &[Column; 256], overlays: &[Overlay]) -> ores::ChunkOres {
        ores::chunk_ores(
            cx,
            cz,
            self.ore_seed.unwrap_or(0),
            if self.ore_seed.is_some() { chunk_top(cols, overlays) } else { MIN_Y },
            self.generation,
        )
    }

    /// Chunk (cx, cz)'s columns, in z-then-x order.
    fn chunk_columns(&self, cx: i32, cz: i32) -> [Column; 256] {
        let w = (self.cw * 16) as usize;
        let mut chunk = [self.cols[0]; 256];
        for lz in 0..16 {
            for lx in 0..16 {
                let (px, pz) = ((cx - self.cx0) * 16 + lx, (cz - self.cz0) * 16 + lz);
                chunk[(lz * 16 + lx) as usize] = self.cols[pz as usize * w + px as usize];
            }
        }
        chunk
    }

    fn chunk_overlays(&self, cx: i32, cz: i32) -> &[Overlay] {
        self.overlays.get(&(cx, cz)).map_or(&[][..], |v| v.as_slice())
    }

    /// Chunk (cx, cz) seen from afar a block a column (Distant Horizons' finest), its columns z
    /// then x: each column's ground (as [`lod_column`] gives it) and, bottom up, the runs (y
    /// from, y to, state as [`State::far`] gives it) of what stands on it: its trees' wood and
    /// foliage, fallen logs, lily pads and other plants floating on water, structures, as the
    /// chunk holds them (laid as [`fill_section`] lays them). Not the plants on the ground (a far
    /// view doesn't draw them), nor what is under water, nor caves.
    pub fn lod_chunk(&self, cx: i32, cz: i32) -> Vec<(LodColumn, Vec<(i32, i32, State)>)> {
        let w = (self.cw * 16) as usize;
        let mut by_column: Vec<Vec<&Overlay>> = vec![Vec::new(); 256];
        for o in self.chunk_overlays(cx, cz) {
            by_column[o.z as usize * 16 + o.x as usize].push(o);
        }
        (0..256)
            .map(|i| {
                let (lx, lz) = ((i % 16) as i32, (i / 16) as i32);
                let c = &self.cols[((cz - self.cz0) * 16 + lz) as usize * w + ((cx - self.cx0) * 16 + lx) as usize];
                // Trees stand on the ground or over water; a structure's blocks may replace them.
                let clear = c.full.max(c.water_top);
                let mut at: Vec<(i32, State)> = Vec::new();
                let floats = c.water_top > c.full;
                for pass in [&[Kind::Foliage][..], &[Kind::Wood, Kind::Root], &[Kind::Plant], &[Kind::Build]] {
                    for o in by_column[i].iter().filter(|o| pass.contains(&o.kind)) {
                        let build = o.kind == Kind::Build;
                        if (build && o.y < c.full)
                            || (!build && o.y < clear)
                            || (o.kind == Kind::Foliage && o.y == c.full && c.cap != State::AIR)
                            || (o.kind == Kind::Plant && !(floats && o.y == c.water_top))
                        {
                            continue;
                        }
                        match at.iter().position(|(y, _)| *y == o.y) {
                            None => at.push((o.y, o.state)),
                            // Wood through foliage; a structure over anything.
                            Some(k) if build || at[k].1.is_foliage() => at[k].1 = o.state,
                            Some(_) => {}
                        }
                    }
                }
                at.sort_unstable_by_key(|(y, _)| *y);
                let mut runs: Vec<(i32, i32, State)> = Vec::new();
                for (y, s) in at {
                    let s = s.far();
                    match runs.last_mut() {
                        Some(r) if r.1 == y && r.2 == s => r.1 = y + 1,
                        _ => runs.push((y, y + 1, s)),
                    }
                }
                (lod_of(c), runs)
            })
            .collect()
    }

    /// Moves the tile by whole chunks (planned in a continent's own coordinates, it is placed in
    /// the world's).
    pub fn shift(&mut self, dcx: i32, dcz: i32) {
        self.cx0 += dcx;
        self.cz0 += dcz;
        self.overlays =
            std::mem::take(&mut self.overlays).into_iter().map(|((cx, cz), v)| ((cx + dcx, cz + dcz), v)).collect();
        let (dx, dz) = (dcx * 16, dcz * 16);
        self.marks = std::mem::take(&mut self.marks)
            .into_iter()
            .map(|((cx, cz), v)| {
                ((cx + dcx, cz + dcz), v.into_iter().map(|(p, s)| ([p[0] + dx, p[1], p[2] + dz], s)).collect())
            })
            .collect();
        self.entities = std::mem::take(&mut self.entities)
            .into_iter()
            .map(|((cx, cz), v)| {
                (
                    (cx + dcx, cz + dcz),
                    v.into_iter().map(|(p, id, s)| ([p[0] + dx as f32, p[1], p[2] + dz as f32], id, s)).collect(),
                )
            })
            .collect();
    }

    /// Tiles of the same chunks (each planned from a continent of its own) as one: each column,
    /// and the trees' and plants' blocks and structures' marks on it, from the tile `owner` gives
    /// it by its block x and z (an index into `tiles`).
    pub fn merge(mut tiles: Vec<Tile>, owner: impl Fn(i32, i32) -> usize) -> Tile {
        assert!(!tiles.is_empty(), "a tile to merge");
        let (cx0, cz0, cw, ch) = (tiles[0].cx0, tiles[0].cz0, tiles[0].cw, tiles[0].ch);
        assert!(tiles.iter().all(|t| (t.cx0, t.cz0, t.cw, t.ch) == (cx0, cz0, cw, ch)), "tiles of the same chunks");
        let w = (cw * 16) as usize;
        let last = tiles.len() - 1;
        let own = |k: usize, x: i32, z: i32| owner(x, z).min(last) == k;
        let mut cols = tiles[0].cols.clone();
        for (i, c) in cols.iter_mut().enumerate() {
            let k = owner(cx0 * 16 + (i % w) as i32, cz0 * 16 + (i / w) as i32).min(last);
            if k != 0 {
                *c = tiles[k].cols[i];
            }
        }
        let mut overlays: HashMap<(i32, i32), Vec<Overlay>> = HashMap::new();
        let (mut marks, mut entities): (HashMap<_, Vec<_>>, HashMap<_, Vec<_>>) = (HashMap::new(), HashMap::new());
        for (k, t) in tiles.iter_mut().enumerate() {
            for ((cx, cz), list) in std::mem::take(&mut t.overlays) {
                overlays
                    .entry((cx, cz))
                    .or_default()
                    .extend(list.into_iter().filter(|o| own(k, cx * 16 + o.x as i32, cz * 16 + o.z as i32)));
            }
            for (c, list) in std::mem::take(&mut t.marks) {
                marks.entry(c).or_default().extend(list.into_iter().filter(|(p, _)| own(k, p[0], p[2])));
            }
            for (c, list) in std::mem::take(&mut t.entities) {
                entities
                    .entry(c)
                    .or_default()
                    .extend(list.into_iter().filter(|(p, _, _)| own(k, p[0].floor() as i32, p[2].floor() as i32)));
            }
        }
        for list in overlays.values_mut() {
            list.sort_by_key(|b| b.y);
        }
        let trees = tiles.iter().map(|t| t.trees).sum();
        let plants = tiles.iter().map(|t| t.plants).sum();
        let max_y = tiles.iter().map(|t| t.max_y).max().unwrap_or(MIN_Y);
        Tile {
            cx0,
            cz0,
            cw,
            ch,
            cols,
            overlays,
            marks,
            entities,
            ore_seed: tiles[0].ore_seed,
            generation: tiles[0].generation,
            sea: tiles[0].sea,
            trees,
            plants,
            max_y,
        }
    }

    /// Chunk (cx, cz)'s structures' block entity data (at block positions) and entities.
    pub fn chunk_marks(&self, cx: i32, cz: i32) -> (&[([i32; 3], String)], &[([f32; 3], String, String)]) {
        (
            self.marks.get(&(cx, cz)).map_or(&[][..], |v| v.as_slice()),
            self.entities.get(&(cx, cz)).map_or(&[][..], |v| v.as_slice()),
        )
    }

    /// Whether chunk (cx, cz) is in the tile.
    pub fn holds(&self, cx: i32, cz: i32) -> bool {
        (self.cx0..self.cx0 + self.cw).contains(&cx) && (self.cz0..self.cz0 + self.ch).contains(&cz)
    }

    /// Block column (x, z)'s ground: the highest solid block's y + 1 (a partial block on top
    /// counts), and the water's surface above it, if any.
    pub fn ground(&self, x: i32, z: i32) -> (i32, Option<i32>) {
        let w = (self.cw * 16) as usize;
        let c = &self.cols[(z - self.cz0 * 16) as usize * w + (x - self.cx0 * 16) as usize];
        (c.full + (c.cap != State::AIR) as i32, (c.water_top > c.full).then_some(c.water_top))
    }

    /// Chunk (cx, cz)'s blocks from `min_y` up, `height` of them, as [`State`] indices into
    /// `out` (y, then z, then x: `((y - min_y) * 16 + z) * 16 + x`), as the save writer writes
    /// them. Returns the y above the highest block that isn't air.
    pub fn chunk_states(&self, cx: i32, cz: i32, min_y: i32, height: i32, out: &mut [u32]) -> i32 {
        assert!(self.holds(cx, cz) && out.len() >= (height * 256) as usize);
        let cols = self.chunk_columns(cx, cz);
        let overlays = self.chunk_overlays(cx, cz);
        let ores = self.chunk_ores(cx, cz, &cols, overlays);
        let caves = self.chunk_caves(cx, cz, &cols);
        let top = chunk_top(&cols, overlays).min(min_y + height);
        out[..(height * 256) as usize].fill(State::AIR.index() as u32);
        let mut states = vec![State::AIR; 4096];
        for sy in min_y.div_euclid(16)..=(top - 1).div_euclid(16) {
            fill_section(&cols, overlays, &ores, &caves, cx, cz, sy, &mut states);
            for (i, b) in states.iter().enumerate() {
                let y = sy * 16 + (i / 256) as i32;
                if (min_y..min_y + height).contains(&y) {
                    out[((y - min_y) * 256) as usize + i % 256] = b.index() as u32;
                }
            }
        }
        top
    }

    /// Chunk (cx, cz)'s biomes in three dimensions, one per 4 × 4 × 4 blocks from `min_y` up,
    /// `height` blocks (y, then z, then x; indices into [`blocks::BIOMES`]): the ground's, and
    /// underground in worlds from mod 0.26 the caves' own where they have one.
    pub fn chunk_biomes3d(&self, cx: i32, cz: i32, min_y: i32, height: i32) -> Vec<u8> {
        let cols = self.chunk_columns(cx, cz);
        let kinds = caves::Kinds { generation: self.generation, sea: self.sea };
        let seed = self.ore_seed.unwrap_or(0);
        let layers = (height / 4).max(1) as usize;
        let mut out = vec![0u8; layers * 16];
        for bz in 0..4 {
            for bx in 0..4 {
                let (lx, lz) = (bx * 4 + 1, bz * 4 + 1);
                let col = &cols[lz * 16 + lx];
                let ground = blocks::biome_index(col.biome);
                let (x, z) = (cx * 16 + lx as i32, cz * 16 + lz as i32);
                for q in 0..layers {
                    let y = min_y + q as i32 * 4 + 2;
                    out[q * 16 + bz * 4 + bx] =
                        caves::cave_biome(col, x, y, z, kinds, seed).map_or(ground, blocks::biome_index);
                }
            }
        }
        out
    }

    /// Chunk (cx, cz)'s biomes, one per 4×4 columns (z, then x), as indices into [`blocks::BIOMES`].
    pub fn chunk_biomes(&self, cx: i32, cz: i32) -> [u8; 16] {
        let cols = self.chunk_columns(cx, cz);
        let mut out = [0u8; 16];
        for bz in 0..4 {
            for bx in 0..4 {
                out[bz * 4 + bx] = blocks::biome_index(cols[(bz * 4 + 1) * 16 + bx * 4 + 1].biome);
            }
        }
        out
    }
}

/// The y above a chunk's highest block: its ground, water or partial blocks, and its trees.
fn chunk_top(cols: &[Column; 256], overlays: &[Overlay]) -> i32 {
    let ground = cols.iter().map(|c| c.full.max(c.water_top) + (c.cap != State::AIR) as i32).max().unwrap_or(MIN_Y);
    ground.max(overlays.last().map_or(MIN_Y, |b| b.y + 1))
}

/// The blocks of `caves`' mask values.
const CAVE_BLOCKS: [Block; caves::CODES] = {
    use Block::*;
    [
        Air,
        Air,
        Lava,
        Water,
        DripstoneBlock,
        Basalt,
        SmoothBasalt,
        MossBlock,
        MossCarpet,
        GlowLichenUp,
        PointedDripstoneDownTip,
        PointedDripstoneDownFrustum,
        PointedDripstoneDownMiddle,
        PointedDripstoneDownBase,
        PointedDripstoneUpTip,
        PointedDripstoneUpFrustum,
        PointedDripstoneUpMiddle,
        PointedDripstoneUpBase,
        CaveVines,
        CaveVinesBerries,
        CaveVinesPlant,
        CaveVinesPlantBerries,
        GlowLichenNorth,
        GlowLichenEast,
        GlowLichenSouth,
        GlowLichenWest,
        WaterSpring,
        LavaSpring,
        WaterSpring,
        Sculk,
        SculkVeinDown,
        SculkSensor,
        SculkShrieker,
        SporeBlossom,
        Azalea,
        FloweringAzalea,
    ]
};

/// Section `sy` of a chunk: its ground, then its trees (foliage only into air, wood also
/// through partial blocks and foliage of another tree, a trunk's base into the ground), then
/// its plants in what air is left. `states` is 16³, y then z then x.
#[allow(clippy::too_many_arguments)]
fn fill_section(
    cols: &[Column; 256],
    overlays: &[Overlay],
    ores: &ores::ChunkOres,
    caves: &caves::CaveMask,
    cx: i32,
    cz: i32,
    sy: i32,
    states: &mut [State],
) {
    for ly in 0..16 {
        let y = sy * 16 + ly;
        for lz in 0..16 {
            for lx in 0..16 {
                let i = ((ly * 16 + lz) * 16 + lx) as usize;
                states[i] = block_at(&cols[(lz * 16 + lx) as usize], cx * 16 + lx, y, cz * 16 + lz);
                // Caves, out of anything but bedrock and water; their linings and floors only
                // out of rock.
                let k = caves.at(lx, y, lz);
                if k != 0
                    && states[i] != Block::Bedrock.into()
                    && states[i] != Block::Water.into()
                    && (caves::opens(k) || states[i] != State::AIR)
                {
                    states[i] = CAVE_BLOCKS[k as usize].into();
                }
            }
        }
    }
    // Ores and other rock, into the rock that takes them, before the trees' roots.
    if sy * 16 < ores.top {
        for ly in 0..16 {
            for lz in 0..16 {
                for lx in 0..16 {
                    let k = ores.at(lx, sy * 16 + ly, lz);
                    if k == 0 {
                        continue;
                    }
                    let i = ((ly * 16 + lz) * 16 + lx) as usize;
                    // Touching air within this section (a section's edge counts as buried).
                    let exposed = || {
                        [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)].iter().any(
                            |(dx, dy, dz)| {
                                let (nx, ny, nz) = (lx + dx, ly + dy, lz + dz);
                                (0..16).contains(&nx)
                                    && (0..16).contains(&ny)
                                    && (0..16).contains(&nz)
                                    && states[((ny * 16 + nz) * 16 + nx) as usize] == State::AIR
                            },
                        )
                    };
                    let col = &cols[(lz * 16 + lx) as usize];
                    if let Some(b) = ores::apply(
                        k,
                        states[i],
                        col.biome,
                        col.bands,
                        exposed,
                        cx * 16 + lx,
                        sy * 16 + ly,
                        cz * 16 + lz,
                    ) {
                        states[i] = b;
                    }
                }
            }
        }
    }
    let from = overlays.partition_point(|b| b.y < sy * 16);
    let to = overlays.partition_point(|b| b.y < sy * 16 + 16);
    for pass in [&[Kind::Foliage][..], &[Kind::Wood, Kind::Root], &[Kind::Plant, Kind::Submerged], &[Kind::Build]] {
        for b in overlays[from..to].iter().filter(|b| pass.contains(&b.kind)) {
            // Nothing stands over a cave's mouth: a column whose ground, or the snow or other
            // partial block on it, a cave opened keeps none of its plants or fallen logs.
            if matches!(b.kind, Kind::Plant | Kind::Wood) {
                let (x, z, full) = (b.x as i32, b.z as i32, cols[b.z as usize * 16 + b.x as usize].full);
                if caves::opens(caves.at(x, full - 1, z)) || caves::opens(caves.at(x, full, z)) {
                    continue;
                }
            }
            let i = (((b.y - sy * 16) * 16 + b.z as i32) * 16 + b.x as i32) as usize;
            let here = states[i];
            let fits = (b.kind == Kind::Build && here != Block::Bedrock.into())
                || (here == State::AIR && b.kind != Kind::Submerged && b.kind != Kind::Build)
                || (b.kind == Kind::Submerged && here == Block::Water.into())
                || (b.kind == Kind::Wood && (here.is_partial() || here.is_foliage()))
                || (b.kind == Kind::Root && here != Block::Bedrock.into() && !here.is_partial());
            if fits {
                states[i] = b.state;
            }
        }
    }
}

/// Exports the square of continent `c` (built from the settings `s`) that `o` asks for into a
/// new save in `o.saves_dir`, and reports what it wrote. `progress(done, total)` is called as
/// each region is begun and once more at the end (`total` is one more than the number of
/// regions). An error if the game is older than 1.21.5, if the terrain is taller than vanilla's
/// world and the game's overworld definition isn't there to raise it with, or if a file can't be
/// written.
pub fn export(
    c: &Continent,
    s: &Settings,
    o: &ExportOptions,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> io::Result<ExportReport> {
    let t0 = Instant::now();
    // Chunk-aligned bounds.
    let x0 = o.x0.div_euclid(16) * 16;
    let z0 = o.z0.div_euclid(16) * 16;
    let size = (o.size.max(16) + 15) / 16 * 16;
    let (cx0, cz0, cn) = (x0 >> 4, z0 >> 4, size >> 4);
    let top_limit = MIN_Y + MAX_HEIGHT - 1;

    if o.mc.data_version < DATA_VERSION_1_21_5 {
        return Err(io::Error::other(format!(
            "Minecraft {} is older than 1.21.5, the oldest version the exporter supports",
            o.mc.name
        )));
    }
    let format = o.mc.save_format();
    let chunk_version = o.mc.written_data_version();
    // The mod is built for 26.3, so its blocks only go into 26.3 saves.
    let partials = Partials { snow: true, mod_layers: o.layer_blocks && format == SaveFormat::V26_3, whole: false };
    let plant_trees = o.trees && format == SaveFormat::V26_3;
    let ground_plants = o.plants && format == SaveFormat::V26_3;
    let plan = PlanOptions {
        partials,
        trees: plant_trees,
        plants: ground_plants,
        top_limit,
        ore_seed: Some(s.seed),
        generation: NEWEST_GENERATION,
        vanilla: None,
    };
    // Each region is generated this much wider when planting (see `tile_margin`).
    let margin = tile_margin(&plan);
    let (mut tree_count, mut plant_count) = (0usize, 0usize);
    let (dir, name) = unique_dir(&o.saves_dir, &o.name);
    let region_dir = match format {
        SaveFormat::V26_3 => dir.join("dimensions/minecraft/overworld/region"),
        SaveFormat::V1_21_5 => dir.join("region"),
    };
    fs::create_dir_all(&region_dir)?;
    let entity_dir = dir.join("dimensions/minecraft/overworld/entities");
    // The continent's structures, planned as the mod's generator plans them.
    let sites: Vec<structures::plan::Site> = match (&o.structures, format) {
        (Some(recipes), SaveFormat::V26_3) => {
            let biomes = c.region_biomes(s);
            let mut names: Vec<&str> = recipes.iter().map(|n| n.as_str()).collect();
            names.extend(biomes.iter().map(|b| b.name.as_str()));
            let rates = structures::plan::Rates { enabled: true, rates: HashMap::new(), generation: NEWEST_GENERATION };
            structures::plan::plan_continent(c, s, &names, s.seed as u64, c.sea, &rates, &[])
        }
        _ => Vec::new(),
    };
    let mut structure_count = 0;

    // Regions overlapping the chunk range.
    let (rx0, rx1) = (cx0.div_euclid(32), (cx0 + cn - 1).div_euclid(32));
    let (rz0, rz1) = (cz0.div_euclid(32), (cz0 + cn - 1).div_euclid(32));
    let regions: Vec<(i32, i32)> = (rz0..=rz1).flat_map(|rz| (rx0..=rx1).map(move |rx| (rx, rz))).collect();
    let total = regions.len() + 1;
    let mut bytes = 0u64;
    let mut chunks = 0usize;
    let mut max_y = MIN_Y;
    let mut icon = vec![(0.0f32, f32::NAN, 0u8); 64 * 64];

    for (k, &(rx, rz)) in regions.iter().enumerate() {
        progress(k, total);
        // This region's part of the export, in chunks.
        let (ax0, ax1) = ((rx * 32).max(cx0), (rx * 32 + 31).min(cx0 + cn - 1));
        let (az0, az1) = ((rz * 32).max(cz0), (rz * 32 + 31).min(cz0 + cn - 1));
        let (w, h) = (((ax1 - ax0 + 1) * 16) as usize, ((az1 - az0 + 1) * 16) as usize);
        let m = margin as usize;
        let gw = w + 2 * m;
        let mut area = generate_area(c, s, ax0 * 16 - margin, az0 * 16 - margin, gw, h + 2 * m);
        let at = |x: usize, z: usize| (z + m) * gw + x + m;
        let (gx0, gz0) = (ax0 * 16 - margin, az0 * 16 - margin);
        let here: Vec<&structures::plan::Site> =
            sites.iter().filter(|st| st.touches(gx0, gz0, gx0 + gw as i32 - 1, gz0 + (h + 2 * m) as i32 - 1)).collect();
        structure_count +=
            here.iter().filter(|st| st.touches(ax0 * 16, az0 * 16, ax1 * 16 + 15, az1 * 16 + 15)).count();
        let tile = plan_tile_with(Some(c), s, c.sea, &mut area, ax0, az0, ax1 - ax0 + 1, az1 - az0 + 1, &plan, &here);
        tree_count += tile.trees;
        plant_count += tile.plants;
        max_y = max_y.max(tile.max_y);
        // Icon samples that fall in this region.
        for (iz, row) in icon.chunks_mut(64).enumerate() {
            for (ix, px) in row.iter_mut().enumerate() {
                let bx = x0 + ((ix as f32 + 0.5) * size as f32 / 64.0) as i32 - ax0 * 16;
                let bz = z0 + ((iz as f32 + 0.5) * size as f32 / 64.0) as i32 - az0 * 16;
                if bx >= 0 && bz >= 0 && (bx as usize) < w && (bz as usize) < h {
                    let i = at(bx as usize, bz as usize);
                    *px = (area.top[i], area.water[i], area.mat[i]);
                }
            }
        }
        let list: Vec<(i32, i32)> = (az0..=az1).flat_map(|cz| (ax0..=ax1).map(move |cx| (cx, cz))).collect();
        let encoded: Vec<(usize, Vec<u8>)> = list
            .par_iter()
            .map(|&(cx, cz)| {
                let index = (cx.rem_euclid(32) + cz.rem_euclid(32) * 32) as usize;
                let (cols, overlays) = (tile.chunk_columns(cx, cz), tile.chunk_overlays(cx, cz));
                let (ores, caves) = (tile.chunk_ores(cx, cz, &cols, overlays), tile.chunk_caves(cx, cz, &cols));
                let (marks, _) = tile.chunk_marks(cx, cz);
                (index, chunk_bytes(&cols, overlays, &ores, &caves, marks, cx, cz, chunk_version, format))
            })
            .collect();
        chunks += encoded.len();
        bytes += write_region(&region_dir.join(format!("r.{rx}.{rz}.mca")), &encoded)?;
        // The structures' animals, carts and boats.
        let animals: Vec<(usize, Vec<u8>)> = list
            .iter()
            .filter_map(|&(cx, cz)| {
                let (_, es) = tile.chunk_marks(cx, cz);
                (!es.is_empty()).then(|| {
                    (
                        (cx.rem_euclid(32) + cz.rem_euclid(32) * 32) as usize,
                        entity_chunk_bytes(es, cx, cz, chunk_version),
                    )
                })
            })
            .collect();
        if !animals.is_empty() {
            fs::create_dir_all(&entity_dir)?;
            bytes += write_region(&entity_dir.join(format!("r.{rx}.{rz}.mca")), &animals)?;
        }
    }

    // Spawn on the land nearest the middle of the area.
    let (mx, mz) = (x0 + size / 2, z0 + size / 2);
    let probe = 96;
    let a = generate_area(c, s, mx - probe / 2, mz - probe / 2, probe as usize, probe as usize);
    let best = (0..a.top.len()).filter(|&i| !a.water[i].is_finite()).min_by_key(|&i| {
        let (x, z) = ((i % probe as usize) as i32 - probe / 2, (i / probe as usize) as i32 - probe / 2);
        x * x + z * z
    });
    let spawn = match best {
        Some(i) => [
            mx - probe / 2 + (i % probe as usize) as i32,
            a.top[i].ceil() as i32 + 1,
            mz - probe / 2 + (i / probe as usize) as i32,
        ],
        None => [mx, (a.water[a.top.len() / 2].max(c.sea) as i32) + 1, mz],
    };

    // Raise the world height if the terrain needs it.
    let world_height = (((max_y + 32 - MIN_Y) + 15) / 16 * 16).clamp(VANILLA_HEIGHT, MAX_HEIGHT);
    let datapack = world_height > VANILLA_HEIGHT;
    if datapack {
        write_height_datapack(&dir, world_height, &o.mc)?;
    }
    match format {
        SaveFormat::V26_3 => {
            let data = dir.join("data/minecraft");
            fs::create_dir_all(&data)?;
            fs::write(
                data.join("world_gen_settings.dat"),
                world_gen_settings_v26_3(s.seed as i64, o.mc.data_version)?,
            )?;
            fs::write(dir.join("level.dat"), level_dat_v26_3(&name, spawn, o.creative, &o.mc, datapack)?)?;
        }
        SaveFormat::V1_21_5 => {
            fs::write(dir.join("level.dat"), level_dat_v1_21_5(&name, s.seed as i64, spawn, o.creative, datapack)?)?;
        }
    }
    fs::write(dir.join("icon.png"), icon_png(&icon)?)?;
    // The recipe, so a world worth keeping can be turned back into settings (or a biome).
    let recipe = serde_json::json!({
        "engine": terrain_core::ENGINE_VERSION,
        "export": { "x0": x0, "z0": z0, "size": size },
        "settings": s,
    });
    fs::write(dir.join("terrain_tool.json"), serde_json::to_vec_pretty(&recipe).map_err(io::Error::other)?)?;
    progress(total, total);

    Ok(ExportReport {
        path: dir,
        name,
        chunks,
        regions: regions.len(),
        bytes,
        world_height,
        max_y,
        spawn,
        ms: t0.elapsed().as_secs_f64() * 1000.0,
        layer_blocks: partials.mod_layers,
        trees: tree_count,
        plants: plant_count,
        structures: structure_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain column of grass over stone, its ground at `full`, no caves.
    pub(crate) fn stone_column(full: i32) -> Column {
        Column {
            full,
            cap: State::AIR,
            water_top: full,
            ice: false,
            surface: Block::GrassBlock,
            sub: Block::Dirt,
            soil: 3,
            deep: Block::Stone,
            banded_from: i32::MAX,
            bands: Material::Grass,
            basement: MIN_Y,
            cave_top: MIN_Y,
            cave: caves::CaveCol::NONE,
            flood: 0,
            biome: "minecraft:plains",
        }
    }

    /// A desert's sandstone and a canyon's beds go down to the basement; stone below it,
    /// deepslate under Y 0, whatever the surface.
    #[test]
    fn basement_under_every_cover() {
        let column = |surface: Block, sub: Block, deep: Block, mat: Material| Column {
            full: 90,
            cap: State::AIR,
            water_top: 90,
            ice: false,
            surface,
            sub,
            soil: 3,
            deep,
            banded_from: banded_from(mat, 3).unwrap_or(i32::MAX),
            bands: mat,
            basement: 40,
            cave_top: MIN_Y,
            cave: caves::CaveCol::NONE,
            flood: 0,
            biome: "minecraft:desert",
        };
        let desert = column(Block::Sand, Block::Sand, Block::Sandstone, Material::Sand);
        assert_eq!(block_at(&desert, 0, 60, 0), Block::Sandstone.into());
        assert_eq!(block_at(&desert, 0, 39, 0), Block::Stone.into());
        assert_eq!(block_at(&desert, 0, -20, 0), Block::Deepslate.into());
        assert_eq!(block_at(&desert, 0, 89, 0), Block::Sand.into());
        let canyon = column(Block::Terracotta, Block::Terracotta, Block::Terracotta, Material::Strata);
        assert_ne!(block_at(&canyon, 0, 60, 0), Block::Stone.into());
        assert_eq!(block_at(&canyon, 0, 20, 0), Block::Stone.into());
        let grass = column(Block::GrassBlock, Block::Dirt, Block::Stone, Material::Grass);
        assert_eq!(block_at(&grass, 0, 60, 0), Block::Stone.into());
        assert_eq!(block_at(&grass, 0, 88, 0), Block::Dirt.into());
    }

    #[test]
    fn json_height_edit() {
        let j = r#"{"height":384,"logical_height":384,"min_y":-64}"#;
        let e = set_json_int(&set_json_int(j, "height", 1024), "logical_height", 1024);
        assert_eq!(e, r#"{"height":1024,"logical_height":1024,"min_y":-64}"#);
    }
}
