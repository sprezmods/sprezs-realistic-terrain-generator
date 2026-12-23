//! The Minecraft mod's world generator: terrain-core's world of continents (`World`) as
//! chunks, the way exports write them (`mc_export::plan_tile`), behind a C ABI the mod calls
//! through Java's foreign function API (`dev.terraintool.world.Native`), or through Java's native
//! interface (`jni`, for the mod's builds for older Minecraft and Java).
//!
//! A world is opened with its definition (the continent scale, the distance between
//! continents and the recipes its continents are rolled from, as the tuner's World view sends
//! them; built-in starters and wonders without one) and the game's seed. Chunks are planned a
//! tile at a time (16 × 16 chunks), each tile from the continents whose squares it touches, or
//! as open sea. In a world spaced by coasts, where continents come within a stone's throw of
//! each other and their squares overlap, each column is the continent's whose land is nearest
//! (its reef and stacks counting); in one spaced by squares, the tile is the one continent's
//! nearest it. Continents are built when a tile first needs them (a second or two for an 8 km
//! one) and kept, a few at a time; so are tiles. Everything is deterministic, so a chunk comes
//! out the same whenever it is asked for, in any order, on any thread.
//!
//! Beyond a continent's square its own sea (its outermost cells repeated) slopes down over a
//! shelf to the open sea floor, which runs on between continents.

// Everything public says what it is: one without a doc comment is a warning.
#![warn(missing_docs)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use mc_export::blocks::{biome_index, state_count, State, BIOMES};
use mc_export::structures::plan::{plan_continent, Rates, Site};
pub use mc_export::NEWEST_GENERATION;
use mc_export::{plan_tile, plan_tile_with, tile_margin, Partials, PlanOptions, Tile, MIN_Y};
use serde::{Deserialize, Serialize};
use terrain_core::flora::{Species, TreeShape};
use terrain_core::noise::{smoothstep, Simplex};
use terrain_core::spacing::offshore_reach;
use terrain_core::{
    builtin_biomes, generate_area, preview, Area, AreaStats, Continent, ContinentRecipe, Placed, Settings, Travel,
    World, WorldRules,
};

pub mod ffi;
#[cfg(feature = "jni")]
pub mod jni;
pub mod vanilla;

/// The generation continents of mixed biomes came with ([`WorldRules::mixed_biomes`]). A
/// definition of an older generation keeps one biome per continent whatever it says, as the
/// versions it came from made it: they don't know the setting.
pub const MIXED_GENERATION: u32 = 2;

/// The generation a definition's own tree species came with ([`WorldDef::species`]). A definition
/// of an older generation plants the built-in species whatever it says, as the versions it came
/// from did: they don't know the field.
pub const SPECIES_GENERATION: u32 = 2;

/// The most tree species of its own a definition may bring: far more than anyone makes in the
/// tuner's tree lab.
const MAX_SPECIES: usize = 256;

/// Chunks to a tile's side.
pub const TILE_CHUNKS: i32 = 16;
/// How many ints a column of [`Gen::lod`] takes.
pub const LOD_INTS: usize = 16;
/// Ints a tree takes in [`Gen::trees`]' output.
pub const TREE_INTS: usize = 10;
/// Continents and tiles kept.
const KEEP_CONTINENTS: usize = 8;
/// How many continents the far views (Distant Horizons, the mod's own) keep of their own: those
/// they need that the chunks don't, so their wide requests never push out the ones chunks are
/// being made from. A far view 16 km round touches 25 to 35 big continents and asks nearest
/// first, round and round; kept 6, each round built most of them again (a continent is about
/// 5 MB). Of small ones (a quarter the size) it touches nearly 300, a far tile of 4 km a dozen.
const KEEP_LOD_CONTINENTS: usize = 48;
/// The most continents one far-view request samples (the nearest to it): every one a far tile of
/// small continents touches (with 6, 4 km tiles dropped half their islands, drawn as open sea).
const LOD_NEAR: usize = 24;
const KEEP_TILES: usize = 48;

/// What the mod hands over: the world's rules and its continents' recipes, as the tuner's World
/// view writes them (`config/terraintool/world.json`). Any of it may be left out.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WorldDef {
    /// How big its continents are and how far apart; the defaults if it doesn't say.
    pub rules: Option<WorldRules>,
    /// The recipes its continents are rolled from; the built-in continents if it has none.
    pub recipes: Vec<NamedRecipe>,
    /// Structures: none in a world whose definition doesn't say (one made before there were
    /// any, so its new chunks match its old).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structures: Option<StructureDef>,
    /// The recipe (by name) the spawn's continent is, if the world names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn: Option<String>,
    /// A tour: each continent type once round the spawn ([`World::touring`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tour: bool,
    /// What the world's generation has, by the mod version it came in (`PlanOptions::generation`):
    /// 0 for worlds made before mod 0.26, which keep generating as they did. One newer than
    /// [`NEWEST_GENERATION`] isn't generated ([`WorldDef::check`]).
    #[serde(skip_serializing_if = "is_zero")]
    pub generation: u32,
    /// Vanilla's structures, as the mod reads them (here only so the world's own keep clear).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vanilla_structures: Option<vanilla::VanillaDef>,
    /// Its terrain (Customize's *Terrain* button): smooth, blocky or vanilla blocks alone.
    /// Worlds whose definition doesn't say are smooth, as every world was before.
    #[serde(skip_serializing_if = "Terrain::is_smooth")]
    pub terrain: Terrain,
    /// How a world of vanilla blocks makes its trees' branches (new ones say `leafy`), in its
    /// generation's way: leafy trees have no fences from generation 2 on
    /// ([`terrain_core::flora::VanillaTrees::in_generation`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vanilla_trees: Option<terrain_core::flora::VanillaTrees>,
    /// Tree species of its own, made or changed in the tuner's tree lab: one with a built-in
    /// species' id takes its place on every continent, any other is planted where a recipe's
    /// forest names it. Only from [`SPECIES_GENERATION`] on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub species: Vec<Species>,
}

impl WorldDef {
    /// Reads a world's definition (JSON; blank for one that says nothing), refused with why, in
    /// words for the player, if it can't be read or this version can't generate it
    /// ([`WorldDef::check`]).
    pub fn read(json: &str) -> Result<WorldDef, String> {
        let def = if json.trim().is_empty() {
            WorldDef::default()
        } else {
            serde_json::from_str(json).map_err(|e| format!("the world definition couldn't be read: {e}"))?
        };
        def.check()?;
        Ok(def)
    }

    /// Whether this version can generate the world: not if its generation is newer than
    /// [`NEWEST_GENERATION`]. A later version made it, and this one would make its chunks still to
    /// come differently from those already made.
    pub fn check(&self) -> Result<(), String> {
        if self.generation > NEWEST_GENERATION {
            return Err(format!(
                "the world was made by a newer version of SRTG (its generation is {}, this version's newest {NEWEST_GENERATION})",
                self.generation
            ));
        }
        Ok(())
    }
}

/// A definition's own tree species as they are planted: the first [`MAX_SPECIES`], each setting
/// that decides how big a tree is and how much of it there is to grow held within the limits of
/// the tuner's sliders (`TreeShape::schema`). The file is untrusted, and a tree a kilometre tall
/// would take the game's memory. The climate settings are left as they are: some built-in desert
/// species grow warmer than their slider goes, and a copy of one changed in the tree lab keeps that.
fn species_within_limits(species: Vec<Species>) -> Vec<Species> {
    let limits: Vec<_> = TreeShape::schema().into_iter().filter(|p| p.group != "Climate").collect();
    species
        .into_iter()
        .take(MAX_SPECIES)
        .map(|mut sp| {
            if let Ok(serde_json::Value::Object(mut shape)) = serde_json::to_value(&sp.shape) {
                for p in &limits {
                    if let Some(v) = shape.get(p.id).and_then(serde_json::Value::as_f64) {
                        shape.insert(p.id.into(), serde_json::json!((v as f32).clamp(p.min, p.max)));
                    }
                }
                if let Ok(held) = serde_json::from_value(serde_json::Value::Object(shape)) {
                    sp.shape = held;
                }
            }
            sp
        })
        .collect()
}

/// A world's terrain.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Terrain {
    /// The mod's layer blocks, drawn and walked smooth, and its trees and plants.
    #[default]
    Smooth,
    /// Whole-block ground (partial heights rounded up, snow too, no layer blocks) under the mod's
    /// own trees and plants.
    Blocky,
    /// Vanilla blocks alone: whole-block ground, trees of logs and leaves, vanilla plants for
    /// the mod's.
    Vanilla,
}

impl Terrain {
    fn is_smooth(&self) -> bool {
        *self == Terrain::Smooth
    }
}

/// The world's structures: whether it has any, and each kind's rate by id (1 as its rules have
/// it, 0 none, 2 twice as many).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct StructureDef {
    /// Whether the world has structures at all.
    pub enabled: bool,
    /// Each kind's rate, by the kind's id; a kind it doesn't name has rate 1.
    pub rates: HashMap<String, f32>,
}

/// One of the kinds of continent a world is made of: a recipe under its name, with its share of
/// the world's continents.
#[derive(Serialize, Deserialize)]
pub struct NamedRecipe {
    /// What it is called ("Bora Bora"): how the game shows it, and what a world's `spawn` and
    /// the structure kinds' lists of continents name it by.
    pub name: String,
    /// What it is like, for the game's world customization.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// What its continents are rolled from: the biome, the continent's rules, and the range each
    /// setting may roll within.
    #[serde(flatten)]
    pub recipe: ContinentRecipe,
    /// Its share of the world's continents, against the other recipes' weights: 1 if it doesn't
    /// say, 0 for none.
    #[serde(default = "one")]
    pub weight: f32,
}

fn one() -> f32 {
    1.0
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The built-in world, written out in full (the world's rules and every built-in continent):
/// what a new world keeps in its save, so later versions of the built-ins never change it.
pub fn builtin_world_json() -> String {
    serde_json::to_string(&WorldDef {
        rules: Some(WorldRules::default()),
        recipes: builtin_recipes(),
        structures: Some(StructureDef { enabled: true, rates: HashMap::new() }),
        spawn: None,
        tour: false,
        generation: 0,
        vanilla_structures: None,
        terrain: Terrain::Smooth,
        vanilla_trees: None,
        species: Vec::new(),
    })
    .expect("the built-in world serialises")
}

/// The built-in continents: every blueprint that starts a continent of its own.
pub fn builtin_recipes() -> Vec<NamedRecipe> {
    builtin_biomes()
        .into_iter()
        .filter_map(|b| {
            let continent = b.continent?;
            Some(NamedRecipe {
                name: b.biome.name.clone(),
                description: Some(b.blurb.clone()).filter(|d| !d.is_empty()),
                recipe: ContinentRecipe {
                    biome: b.biome,
                    continent,
                    world: b.world.unwrap_or_default(),
                    ranges: b.ranges,
                    example: None,
                },
                weight: 1.0,
            })
        })
        .collect()
}

/// The world seed from the game's: the same number when it fits (so a world made from seed
/// 1907 in the game is the tuner's World view on seed 1907), else both halves mixed.
pub fn world_seed(seed: i64) -> u32 {
    if (0..=u32::MAX as i64).contains(&seed) {
        seed as u32
    } else {
        (seed as u64 ^ (seed as u64 >> 32)) as u32
    }
}

/// A continent built, and where its blocks start in the world (chunk-aligned).
pub struct Built {
    /// Its settings: its recipe rolled with its seed, as the world's rules have it.
    pub settings: Settings,
    /// The continent built from them.
    pub continent: Continent,
    /// The world x of its own x 0 (its square's west edge), a multiple of 16.
    pub ox: i32,
    /// The world z of its own z 0 (its square's north edge), a multiple of 16.
    pub oz: i32,
    /// Its square's side (blocks).
    pub size: i32,
    /// Its structures, in its own coordinates.
    pub sites: Vec<Site>,
    /// How far past its coast it has land of other kinds (a lagoon's reef, stacks): blocks.
    pub reach: f32,
    /// The recipe each biome of its settings' palette is of: its own, then the ones mixed in
    /// ([`World::partners`]).
    pub kinds: Vec<usize>,
}

impl Built {
    /// How near its land block (x, z) is (blocks), counting its reef and stacks: from its cells'
    /// distance to the coast, negative on land; off its square, the distance to its edge more.
    fn nearness(&self, x: i32, z: i32) -> f32 {
        let c = &self.continent;
        let size = c.size();
        let (lx, lz) = ((x - self.ox) as f32 + 0.5, (z - self.oz) as f32 + 0.5);
        let off = ((-lx).max(lx - size).max(0.0).powi(2) + (-lz).max(lz - size).max(0.0).powi(2)).sqrt();
        let (gx, gz) = (lx.clamp(0.0, size) / c.cell - 0.5, lz.clamp(0.0, size) / c.cell - 0.5);
        let n = c.n as i64;
        let (ix, iz) = (gx.floor() as i64, gz.floor() as i64);
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let at = |x: i64, z: i64| c.coast_signed[(z.clamp(0, n - 1) * n + x.clamp(0, n - 1)) as usize];
        let top = at(ix, iz) + (at(ix + 1, iz) - at(ix, iz)) * fx;
        let bottom = at(ix, iz + 1) + (at(ix + 1, iz + 1) - at(ix, iz + 1)) * fx;
        -(top + (bottom - top) * fz) + off - self.reach
    }
}

/// Caches of things built once: a map of slots, each filled by whoever asks first while the
/// others wait for it, the oldest dropped beyond `keep`.
struct Cache<K, V> {
    slots: Mutex<(HashMap<K, Arc<OnceLock<V>>>, Vec<K>)>,
    keep: usize,
}

impl<K: std::hash::Hash + Eq + Copy, V: Clone> Cache<K, V> {
    fn new(keep: usize) -> Self {
        Self { slots: Mutex::new((HashMap::new(), Vec::new())), keep }
    }

    /// Whether `k` is kept (or being made).
    fn has(&self, k: K) -> bool {
        self.slots.lock().unwrap_or_else(|p| p.into_inner()).0.contains_key(&k)
    }

    /// `k`'s value if it is kept and made, without counting it as used.
    fn peek(&self, k: K) -> Option<V> {
        let slot = self.slots.lock().unwrap_or_else(|p| p.into_inner()).0.get(&k).cloned();
        slot.and_then(|s| s.get().cloned())
    }

    fn get(&self, k: K, make: impl FnOnce() -> V) -> V {
        let slot = {
            let mut g = self.slots.lock().unwrap_or_else(|p| p.into_inner());
            let (map, order) = &mut *g;
            if let Some(s) = map.get(&k) {
                // Recently used: to the back.
                if let Some(i) = order.iter().position(|o| *o == k) {
                    order.remove(i);
                }
                order.push(k);
                s.clone()
            } else {
                let s = Arc::new(OnceLock::new());
                map.insert(k, s.clone());
                order.push(k);
                while order.len() > self.keep {
                    let old = order.remove(0);
                    map.remove(&old);
                }
                s
            }
        };
        slot.get_or_init(make).clone()
    }
}

/// One of the world's structures: its kind (id and name), its centre (x, y, z) and the columns it
/// covers (x0, z0, x1, z1, inclusive), in the world's coordinates.
#[derive(Clone, Debug, Serialize)]
pub struct SiteAt {
    /// Its kind's identifier ("mediterranean_village").
    pub id: String,
    /// Its kind's name as players read it ("Mediterranean Village").
    pub name: String,
    /// Its centre: x, y (the height it stands at) and z.
    pub at: [i32; 3],
    /// The columns it covers: (x0, z0, x1, z1), inclusive.
    pub bounds: [i32; 4],
}

/// An open world.
pub struct Gen {
    world: World,
    names: Vec<String>,
    sea: f32,
    /// The world's lowest block and how many there are (the game's dimension).
    pub min_y: i32,
    /// How many blocks high the world is, from `min_y` up.
    pub height: i32,
    plan: PlanOptions,
    /// How far beyond a continent's square its sea slopes down to the open floor (blocks).
    shelf: f32,
    /// Spaced by coasts ([`World::coast_spaced`]): a tile may hold several continents.
    coasts: bool,
    floor: Simplex,
    seed: u32,
    rates: Rates,
    /// The game's seed, and vanilla's villages' and outposts' placements, if the world has them
    /// fitted: its own structures keep clear of where they may stand.
    level_seed: i64,
    vanilla: Vec<vanilla::Spread>,
    /// The definition's own tree species ([`WorldDef::species`]), which every continent plants.
    species: Vec<Species>,
    continents: Cache<(i32, i32), Option<Arc<Built>>>,
    /// The far view's own (see `KEEP_LOD_CONTINENTS`).
    lod_continents: Cache<(i32, i32), Option<Arc<Built>>>,
    tiles: Cache<(i32, i32), Arc<Tile>>,
}

/// Where two continents' columns meet, how far either side their sea floors are eased into each
/// other (blocks of nearness).
const SEAM: f32 = 48.0;

/// The open sea's floor below sea level, about as deep as a continent's own sea at its edge.
const OPEN_DEPTH: f32 = 49.0;

impl Gen {
    /// Opens the world `def` defines (what it leaves out as [`WorldDef`] says) for the game's
    /// `seed` and dimension: `height` blocks from `min_y` up. Nothing is built until it is asked
    /// for. Panics, saying why, for a world this version can't generate ([`WorldDef::check`]).
    pub fn new(def: WorldDef, seed: i64, min_y: i32, height: i32) -> Gen {
        if let Err(why) = def.check() {
            panic!("{why}");
        }
        let recipes = if def.recipes.is_empty() { builtin_recipes() } else { def.recipes };
        let mut rules = def.rules.unwrap_or_default();
        if def.generation < MIXED_GENERATION {
            rules.mixed_biomes = 0.0;
        }
        let rates = def.structures.map_or_else(Rates::default, |s| Rates {
            enabled: s.enabled,
            rates: s.rates,
            generation: def.generation,
        });
        let def_vanilla = def.vanilla_structures;
        let species =
            if def.generation >= SPECIES_GENERATION { species_within_limits(def.species) } else { Vec::new() };
        let names: Vec<String> = recipes.iter().map(|r| r.name.clone()).collect();
        let weights: Vec<f32> = recipes.iter().map(|r| r.weight).collect();
        let sea = recipes.first().map_or(63.0, |r| r.recipe.world.sea_level);
        let start = def.spawn.and_then(|s| names.iter().position(|n| *n == s));
        let mut world = World::new(world_seed(seed), rules, recipes.into_iter().map(|r| r.recipe).collect(), &weights)
            .starting_on(start);
        if def.tour {
            world = world.touring();
        }
        let top_limit = min_y + height - 1;
        let vanilla = (def.terrain == Terrain::Vanilla)
            .then(|| def.vanilla_trees.unwrap_or_default().in_generation(def.generation));
        let partials = match def.terrain {
            Terrain::Smooth => Partials { snow: true, mod_layers: true, whole: false },
            Terrain::Blocky | Terrain::Vanilla => Partials { snow: false, mod_layers: false, whole: true },
        };
        let plan = PlanOptions {
            partials,
            trees: true,
            plants: true,
            top_limit,
            ore_seed: Some(world_seed(seed)),
            generation: def.generation,
            vanilla,
        };
        // The shelf leaves open sea between two continents' shelves even where they are
        // closest (half the distance asked for), at least a tile and its margins wide.
        let closest = 0.5 * world.rules.ocean_km * 1000.0;
        let coasts = world.coast_spaced();
        // Spaced by coasts, a tile holds whichever continents come near it, so shelves may meet.
        let shelf = if coasts {
            256.0
        } else {
            ((closest - (TILE_CHUNKS * 16) as f32 - 2.0 * tile_margin(&plan) as f32) / 2.0).clamp(48.0, 400.0)
        };
        Gen {
            world,
            names,
            sea,
            min_y,
            height,
            plan,
            shelf,
            coasts,
            floor: Simplex::new(world_seed(seed) ^ 0x05EA_F100),
            seed: world_seed(seed),
            rates,
            level_seed: seed,
            vanilla: vanilla::spreads(&def_vanilla),
            species,
            continents: Cache::new(KEEP_CONTINENTS),
            lod_continents: Cache::new(KEEP_LOD_CONTINENTS),
            tiles: Cache::new(KEEP_TILES),
        }
    }

    /// The continent of a placed cell, built (and kept) on first use (or taken from the far
    /// view's, if it built it first).
    fn built(&self, p: &Placed) -> Option<Arc<Built>> {
        let key = (p.cell[0], p.cell[1]);
        self.continents.get(key, || self.lod_continents.peek(key).unwrap_or_else(|| self.build(p)))
    }

    /// The continent of a placed cell for the far view: the chunks' if they have it, else its own.
    fn built_lod(&self, p: &Placed) -> Option<Arc<Built>> {
        let key = (p.cell[0], p.cell[1]);
        self.continents.peek(key).unwrap_or_else(|| self.lod_continents.get(key, || self.build(p)))
    }

    fn build(&self, p: &Placed) -> Option<Arc<Built>> {
        {
            let mut settings = self.world.settings(p);
            settings.species = self.species.clone();
            let continent = Continent::build(&settings);
            let (ox, oz) = ((p.origin[0] / 16.0).round() as i32 * 16, (p.origin[1] / 16.0).round() as i32 * 16);
            // Its structures, planned once: by its recipe's name and its biomes'.
            let biomes = continent.region_biomes(&settings);
            let mut names: Vec<&str> = vec![self.names.get(p.recipe).map_or("", |s| s.as_str())];
            names.extend(biomes.iter().map(|b| b.name.as_str()));
            let seed = ((self.seed as u64) << 32)
                ^ (p.seed as u64)
                ^ ((p.cell[0] as u32 as u64) << 16)
                ^ ((p.cell[1] as u32 as u64) << 40);
            // Clear of vanilla's villages and outposts (in the continent's own coordinates).
            let size = continent.size() as i32;
            let keep_out: Vec<[i32; 3]> =
                vanilla::keep_out(&self.vanilla, self.level_seed, ox, oz, ox + size, oz + size)
                    .into_iter()
                    .map(|[x, z, r]| [x - ox, z - oz, r])
                    .collect();
            let sites = plan_continent(&continent, &settings, &names, seed, self.sea, &self.rates, &keep_out);
            let reach = offshore_reach(&settings);
            let mut kinds = vec![p.recipe];
            kinds.extend(self.world.partners(p));
            Some(Arc::new(Built { size: continent.size() as i32, settings, continent, ox, oz, sites, reach, kinds }))
        }
    }

    /// The continent whose square, with its shelf, comes nearest the block rectangle, if any
    /// reaches it.
    fn continent_near(&self, x0: f32, z0: f32, x1: f32, z1: f32) -> Option<Placed> {
        let s = self.shelf;
        self.world.within(x0 - s, z0 - s, x1 + s, z1 + s, 4).into_iter().next()
    }

    /// The continents whose squares, with their shelves, reach into the block rectangle: spaced by
    /// coasts, all of them (a few at most), else the nearest.
    fn continents_near(&self, x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<Arc<Built>> {
        if !self.coasts {
            return self.continent_near(x0, z0, x1, z1).and_then(|p| self.built(&p)).into_iter().collect();
        }
        let s = self.shelf;
        self.world.within(x0 - s, z0 - s, x1 + s, z1 + s, 6).iter().filter_map(|p| self.built(p)).collect()
    }

    /// `continents_near` for the far view (see `built_lod`).
    fn continents_near_lod(&self, x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<Arc<Built>> {
        if !self.coasts {
            return self.continent_near(x0, z0, x1, z1).and_then(|p| self.built_lod(&p)).into_iter().collect();
        }
        let s = self.shelf;
        self.world.within(x0 - s, z0 - s, x1 + s, z1 + s, LOD_NEAR).iter().filter_map(|p| self.built_lod(p)).collect()
    }

    /// The continent block (x, z) is part of, if any: spaced by coasts, the one whose land is
    /// nearest; else the one whose square is.
    fn continent_at(&self, x: i32, z: i32) -> Option<(Placed, Arc<Built>)> {
        let (x0, z0) = (x as f32, z as f32);
        if !self.coasts {
            let p = self.continent_near(x0, z0, x0 + 1.0, z0 + 1.0)?;
            let b = self.built(&p)?;
            return Some((p, b));
        }
        let s = self.shelf;
        self.world
            .within(x0 - s, z0 - s, x0 + 1.0 + s, z0 + 1.0 + s, 6)
            .into_iter()
            .filter_map(|p| {
                let b = self.built(&p)?;
                Some((p, b))
            })
            .min_by(|a, b| a.1.nearness(x, z).total_cmp(&b.1.nearness(x, z)))
    }

    /// The open sea floor at block (x, z).
    fn open_floor(&self, x: f32, z: f32) -> f32 {
        self.sea - OPEN_DEPTH + 5.0 * self.floor.fbm(x as f64 / 300.0, z as f64 / 300.0, 3)
    }

    /// Tile (tx, tz): its chunks planned, from the continent near it, or open sea.
    pub fn tile(&self, tx: i32, tz: i32) -> Arc<Tile> {
        self.tiles.get((tx, tz), || Arc::new(self.plan_tile(tx, tz)))
    }

    fn plan_tile(&self, tx: i32, tz: i32) -> Tile {
        self.plan_rect(tx * TILE_CHUNKS, tz * TILE_CHUNKS, TILE_CHUNKS, &self.plan)
    }

    /// The `n` × `n` chunks from chunk (cx0, cz0) planned as a tile is, with plan options `o`.
    fn plan_rect(&self, cx0: i32, cz0: i32, n: i32, o: &PlanOptions) -> Tile {
        let m = tile_margin(o);
        let (x0, z0) = (cx0 * 16 - m, cz0 * 16 - m);
        let w = (n * 16 + 2 * m) as usize;
        let near = self.continents_near(x0 as f32, z0 as f32, (x0 + w as i32) as f32, (z0 + w as i32) as f32);
        if near.is_empty() {
            let mut area = self.open_area(x0, z0, w);
            let s = Settings::default();
            return plan_tile(None, &s, self.sea, &mut area, cx0, cz0, n, n, o);
        }
        if near.len() == 1 {
            let mut area = self.area_of(&near[0], x0, z0, w);
            return self.plan_on(&near[0], cx0, cz0, n, o, x0, z0, w, &mut area);
        }
        // Each column the continent's whose land is nearest, and the next nearest, and by how
        // much (over the tile and its margin).
        let near_at = |i: usize| {
            let (x, z) = (x0 + (i % w) as i32, z0 + (i / w) as i32);
            let (mut first, mut second) = ((0usize, f32::MAX), (0usize, f32::MAX));
            for (k, b) in near.iter().enumerate() {
                let d = b.nearness(x, z);
                if d < first.1 {
                    second = first;
                    first = (k, d);
                } else if d < second.1 {
                    second = (k, d);
                }
            }
            (first.0, second.0, second.1 - first.1)
        };
        let nearest: Vec<(usize, usize, f32)> = (0..w * w).map(near_at).collect();
        let (side, margin) = ((n * 16) as usize, m as usize);
        let owner = |px: usize, pz: usize| nearest[(pz + margin) * w + px + margin].0;
        // Planned: those with a column of the tile. Their sea floors are eased into the next
        // nearest continent's across the band where they meet, so the floor runs on where the
        // columns change hands (a lagoon's outer wall falls 48 blocks; a shelf beside it, 20).
        let mut planned: Vec<usize> = (0..side * side).map(|i| owner(i % side, i / side)).collect();
        planned.sort_unstable();
        planned.dedup();
        let mut needed: Vec<usize> = planned.clone();
        needed.extend(nearest.iter().filter(|c| c.2 < SEAM).map(|c| c.1));
        needed.sort_unstable();
        needed.dedup();
        let areas: Vec<(usize, Area)> = needed.iter().map(|&k| (k, self.area_of(&near[k], x0, z0, w))).collect();
        let floor = |k: usize, i: usize| areas.iter().find(|(j, _)| *j == k).map(|(_, a)| (a.top[i], a.water[i]));
        let mut eased: Vec<(usize, Vec<f32>)> = Vec::new();
        for &k in &planned {
            let a = &areas.iter().find(|(j, _)| *j == k).expect("planned has an area").1;
            let mut top = a.top.clone();
            for (i, &(first, second, by)) in nearest.iter().enumerate() {
                let wet = a.water[i] > a.top[i];
                if first != k || by >= SEAM || !wet {
                    continue;
                }
                if let Some((other, water)) = floor(second, i).filter(|&(t, w)| w > t) {
                    // Halfway between at the meeting, its own a band's width in.
                    let t = 0.5 * (1.0 - by / SEAM);
                    top[i] = (a.top[i] + t * (other - a.top[i])).min(a.water[i].min(water) - 1.0);
                }
            }
            eased.push((k, top));
        }
        let mut tiles: Vec<Tile> = Vec::new();
        for (k, mut area) in areas {
            if let Some((_, top)) = eased.iter_mut().find(|(j, _)| *j == k) {
                area.top = std::mem::take(top);
                tiles.push(self.plan_on(&near[k], cx0, cz0, n, o, x0, z0, w, &mut area));
            }
        }
        if tiles.len() == 1 {
            return tiles.remove(0);
        }
        Tile::merge(tiles, |x, z| {
            let (px, pz) =
                ((x - cx0 * 16).clamp(0, side as i32 - 1) as usize, (z - cz0 * 16).clamp(0, side as i32 - 1) as usize);
            planned.iter().position(|&k| k == owner(px, pz)).unwrap_or(0)
        })
    }

    /// The world's ground seen from afar, for Distant Horizons: `n` x `n` columns from block
    /// (x0, z0), each `stride` blocks across (sampled at its middle), each the continent's whose
    /// land is nearest (the open sea's floor where there is none), [`LOD_INTS`] ints a column into
    /// `out`: ground (solid below), the partial block on it (a state, or -1), the water's top, ice
    /// (0 or 1), the surface's, soil's and rock's states, the soil's depth, the biome, and its
    /// trees' crown over it (bottom and top y, or i32::MIN for none; the foliage's state), and for
    /// the column a trunk stands in, the trunk (its state, else -1, and its foot); then where its
    /// runs start in `runs` and how many there are. A run is three ints, y from, y to and a
    /// state, bottom up over the ground: at a block a column over whole chunks (Distant Horizons'
    /// finest) the blocks of its trees and structures as the game's chunks hold them (then no
    /// crown is given), else none.
    pub fn lod(&self, x0: i32, z0: i32, n: usize, stride: i32, out: &mut [i32], runs: &mut Vec<i32>) {
        use mc_export::blocks::State;
        use terrain_core::flora::{plant_lod, TreeForm, LEAVES, WOODS};
        const W: usize = LOD_INTS;
        runs.clear();
        let stride = stride.max(1);
        if stride == 1 && n % 16 == 0 && x0.rem_euclid(16) == 0 && z0.rem_euclid(16) == 0 {
            return self.lod_exact(x0, z0, n, out, runs);
        }
        let (sx0, sz0) = (x0 + stride / 2, z0 + stride / 2);
        let span = n as i32 * stride;
        let near = self.continents_near_lod(x0 as f32, z0 as f32, (x0 + span) as f32, (z0 + span) as f32);
        let areas: Vec<Area> = near
            .iter()
            .map(|b| {
                let mut a = terrain_core::generate_area_strided(
                    &b.continent,
                    &b.settings,
                    sx0 - b.ox,
                    sz0 - b.oz,
                    n,
                    n,
                    stride,
                );
                self.shelve_strided(&mut a, b.size);
                a
            })
            .collect();
        let open = near.is_empty().then(|| {
            let mut a = self.open_area(0, 0, 1);
            let mut top = vec![0.0; n * n];
            for (k, t) in top.iter_mut().enumerate() {
                *t = self
                    .open_floor((sx0 + (k % n) as i32 * stride) as f32, (sz0 + (k / n) as i32 * stride) as f32)
                    .round();
            }
            a.x0 = sx0;
            a.z0 = sz0;
            a.w = n;
            a.h = n;
            a.stride = stride;
            a.top = top;
            a.water = vec![self.sea; n * n];
            a.mat = vec![5; n * n];
            a.soil = vec![2; n * n];
            let mut climate = vec![0u8; 2 * n * n];
            for c in climate.chunks_mut(2) {
                c[0] = (12 + 64) as u8;
                c[1] = (1000 / 16) as u8;
            }
            a.climate = climate;
            a.above_snowline = vec![false; n * n];
            a
        });
        // Each column's owner: the continent whose land is nearest.
        let owner: Vec<usize> = (0..n * n)
            .map(|k| {
                let (x, z) = (sx0 + (k % n) as i32 * stride, sz0 + (k / n) as i32 * stride);
                (0..near.len())
                    .min_by(|&a, &b| {
                        near[a].nearness(x, z).partial_cmp(&near[b].nearness(x, z)).unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .unwrap_or(0)
            })
            .collect();
        for k in 0..n * n {
            let a = open.as_ref().unwrap_or_else(|| &areas[owner[k]]);
            let c = mc_export::lod_column(a, k, self.sea, &self.plan);
            let o = &mut out[k * W..k * W + W];
            o[0] = c.full;
            o[1] = if c.cap == State::AIR { -1 } else { c.cap.index() as i32 };
            o[2] = c.water_top;
            o[3] = c.ice as i32;
            o[4] = c.surface.index() as i32;
            o[5] = c.sub.index() as i32;
            o[6] = c.deep.index() as i32;
            o[7] = c.soil;
            o[8] = c.biome as i32;
            o[9] = i32::MIN;
            o[10] = i32::MIN;
            o[11] = -1;
            o[12] = -1;
            o[13] = i32::MIN;
            o[14] = 0;
            o[15] = 0;
        }
        // Their trees: each crown over the columns it covers (at least the one its trunk is in).
        if self.plan.trees {
            for (ci, b) in near.iter().enumerate() {
                let (kinds, trees) = plant_lod(&b.continent, &b.settings, &areas[ci]);
                for t in trees.iter().filter(|t| !t.dead) {
                    let kind = kinds[t.kind as usize];
                    let leaf = LEAVES.iter().position(|l| *l == kind.leaf).unwrap_or(0);
                    let wood = WOODS.iter().position(|w| *w == kind.wood).unwrap_or(0);
                    let (tx, tz) = (t.x + b.ox, t.z + b.oz);
                    let (bottom, top) = (t.y + t.crown_base.round() as i32, t.y + t.height.round() as i32 + 1);
                    let r = t.crown_radius;
                    let (col, row) = (|x: i32| (x - x0).div_euclid(stride), |z: i32| (z - z0).div_euclid(stride));
                    let (i0, i1) = (col((tx as f32 - r) as i32), col((tx as f32 + r) as i32));
                    let (j0, j1) = (row((tz as f32 - r) as i32), row((tz as f32 + r) as i32));
                    let (ti, tj) = (col(tx), row(tz));
                    for j in j0.max(0)..=j1.min(n as i32 - 1) {
                        for i in i0.max(0)..=i1.min(n as i32 - 1) {
                            let k = j as usize * n + i as usize;
                            if owner[k] != ci {
                                continue;
                            }
                            let (cx, cz) = ((sx0 + i * stride) as f32, (sz0 + j * stride) as f32);
                            let d2 = (cx - tx as f32).powi(2) + (cz - tz as f32).powi(2);
                            let mine = i == ti && j == tj;
                            if !mine && d2 > r * r {
                                continue;
                            }
                            // The crown's shape over this column: a cone for a conifer (full
                            // height at the trunk), else rounded, deepest at the trunk.
                            let d = (d2.sqrt() / r.max(0.5)).min(1.0);
                            let (cb, ct) = match kind.form {
                                TreeForm::Conifer => {
                                    (bottom, bottom + ((top - bottom) as f32 * (1.0 - 0.8 * d)).round().max(1.0) as i32)
                                }
                                _ => {
                                    let (mid, half) = ((bottom + top) as f32 / 2.0, (top - bottom) as f32 / 2.0);
                                    let h = half * (1.0 - d * d).sqrt().max(0.3);
                                    (
                                        (mid - h).round() as i32,
                                        ((mid + h).round() as i32).max((mid - h).round() as i32 + 1),
                                    )
                                }
                            };
                            let o = &mut out[k * W..k * W + W];
                            // The tallest crown over a column shows.
                            if ct > o[10] {
                                o[9] = cb.max(o[0] + 1);
                                o[10] = ct;
                                o[11] = self.far_leaves(leaf, t.tone).index() as i32;
                            }
                            if mine {
                                o[12] = self.far_log(wood).index() as i32;
                                o[13] = t.y;
                            }
                        }
                    }
                }
            }
        }
    }

    /// A far crown's block: foliage `LEAVES[leaf]` in its tree's tone, or in a world of vanilla
    /// blocks the vanilla leaves standing in for it.
    fn far_leaves(&self, leaf: usize, tone: u8) -> mc_export::blocks::State {
        use mc_export::blocks::{vanilla_leaf, State};
        if self.plan.vanilla.is_some() {
            State::vanilla_leaves(vanilla_leaf(terrain_core::flora::LEAVES[leaf]), 1)
        } else {
            State::foliage(leaf, 1, tone, 0)
        }
    }

    /// A far trunk's block: the log of `WOODS[wood]`, or the vanilla one standing in for it.
    fn far_log(&self, wood: usize) -> mc_export::blocks::State {
        use mc_export::blocks::{State, VANILLA_WOOD_OF};
        if self.plan.vanilla.is_some() {
            State::vanilla_log(VANILLA_WOOD_OF[wood], 0)
        } else {
            State::log(wood)
        }
    }

    /// The trees standing in the square of `n` x `n` samples a `stride` apart from block (x0, z0),
    /// as the far view draws them (`plant_lod`, their ground read at the stride): [`TREE_INTS`]
    /// ints each into `out`: x, y, z (its foot), its height, crown base and crown radius in tenths
    /// of a block, its form (0 broadleaf, 1 conifer, 2 cactus, 3 palm, 4 mangrove), its foliage's
    /// and its wood's states, and 1 if it stands dead. Each tree is planted by the continent whose
    /// land is nearest its trunk, as [`Gen::lod`] owns its columns.
    pub fn trees(&self, x0: i32, z0: i32, n: usize, stride: i32, out: &mut Vec<i32>) {
        use terrain_core::flora::{plant_lod, TreeForm, LEAVES, WOODS};
        out.clear();
        if !self.plan.trees {
            return;
        }
        let stride = stride.max(1);
        // A sample's border round the square: the planter passes over its area's edge.
        let (ax0, az0, m) = (x0 - stride, z0 - stride, n + 2);
        let (sx0, sz0) = (ax0 + stride / 2, az0 + stride / 2);
        let (span, side) = (m as i32 * stride, n as i32 * stride);
        let near = self.continents_near_lod(ax0 as f32, az0 as f32, (ax0 + span) as f32, (az0 + span) as f32);
        for (ci, b) in near.iter().enumerate() {
            let mut a =
                terrain_core::generate_area_strided(&b.continent, &b.settings, sx0 - b.ox, sz0 - b.oz, m, m, stride);
            self.shelve_strided(&mut a, b.size);
            let (kinds, trees) = plant_lod(&b.continent, &b.settings, &a);
            for t in trees.iter() {
                let (x, z) = (t.x + b.ox, t.z + b.oz);
                if x < x0 || z < z0 || x >= x0 + side || z >= z0 + side {
                    continue;
                }
                let owner = (0..near.len()).min_by(|&p, &q| {
                    near[p].nearness(x, z).partial_cmp(&near[q].nearness(x, z)).unwrap_or(std::cmp::Ordering::Equal)
                });
                if owner != Some(ci) {
                    continue;
                }
                let kind = kinds[t.kind as usize];
                let leaf = LEAVES.iter().position(|l| *l == kind.leaf).unwrap_or(0);
                let wood = WOODS.iter().position(|w| *w == kind.wood).unwrap_or(0);
                let form = match kind.form {
                    TreeForm::Broadleaf => 0,
                    TreeForm::Conifer => 1,
                    TreeForm::Cactus => 2,
                    TreeForm::Palm => 3,
                    TreeForm::Mangrove => 4,
                };
                out.extend_from_slice(&[
                    x,
                    t.y,
                    z,
                    (t.height * 10.0).round() as i32,
                    (t.crown_base * 10.0).round() as i32,
                    (t.crown_radius * 10.0).round() as i32,
                    form,
                    self.far_leaves(leaf, t.tone).index() as i32,
                    self.far_log(wood).index() as i32,
                    t.dead as i32,
                ]);
            }
        }
    }

    /// [`Gen::lod`] at a block a column over whole chunks: the chunks as the game plans them
    /// (trees, fallen logs, structures; not plants or caves), from the game's own tile where it
    /// has planned it, else planned for these chunks alone.
    fn lod_exact(&self, x0: i32, z0: i32, n: usize, out: &mut [i32], runs: &mut Vec<i32>) {
        const W: usize = LOD_INTS;
        let (cx0, cz0, cn) = (x0.div_euclid(16), z0.div_euclid(16), (n / 16) as i32);
        let (tx, tz) = (cx0.div_euclid(TILE_CHUNKS), cz0.div_euclid(TILE_CHUNKS));
        let within = (cx0 + cn - 1).div_euclid(TILE_CHUNKS) == tx && (cz0 + cn - 1).div_euclid(TILE_CHUNKS) == tz;
        let tile = within.then(|| self.tiles.peek((tx, tz))).flatten().unwrap_or_else(|| {
            let o = PlanOptions { ore_seed: None, ..self.plan };
            Arc::new(self.plan_rect(cx0, cz0, cn, &o))
        });
        for cz in cz0..cz0 + cn {
            for cx in cx0..cx0 + cn {
                for (i, (c, column_runs)) in tile.lod_chunk(cx, cz).into_iter().enumerate() {
                    let (x, z) = ((cx - cx0) * 16 + (i % 16) as i32, (cz - cz0) * 16 + (i / 16) as i32);
                    let k = z as usize * n + x as usize;
                    let o = &mut out[k * W..k * W + W];
                    o[0] = c.full;
                    o[1] = if c.cap == mc_export::blocks::State::AIR { -1 } else { c.cap.index() as i32 };
                    o[2] = c.water_top;
                    o[3] = c.ice as i32;
                    o[4] = c.surface.index() as i32;
                    o[5] = c.sub.index() as i32;
                    o[6] = c.deep.index() as i32;
                    o[7] = c.soil;
                    o[8] = c.biome as i32;
                    o[9] = i32::MIN;
                    o[10] = i32::MIN;
                    o[11] = -1;
                    o[12] = -1;
                    o[13] = i32::MIN;
                    o[14] = (runs.len() / 3) as i32;
                    o[15] = column_runs.len() as i32;
                    for (from, to, s) in column_runs {
                        runs.extend([from, to, s.index() as i32]);
                    }
                }
            }
        }
    }

    /// `shelve` for an area at any stride.
    fn shelve_strided(&self, a: &mut Area, size: i32) {
        let st = a.stride.max(1);
        for k in 0..a.w * a.h {
            let (x, z) = (a.x0 + (k % a.w) as i32 * st, a.z0 + (k / a.w) as i32 * st);
            let dx = (-x).max(x - (size - 1)).max(0);
            let dz = (-z).max(z - (size - 1)).max(0);
            if dx == 0 && dz == 0 {
                continue;
            }
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            let t = smoothstep(0.0, self.shelf, d);
            let floor = self.open_floor(x as f32, z as f32);
            let top = (a.top[k] + (floor - a.top[k]) * t).min(self.sea - 2.0 - 4.0 * t);
            a.top[k] = top.round();
            a.water[k] = self.sea;
            if t > 0.5 {
                a.mat[k] = 5;
                a.soil[k] = 2;
            }
        }
    }

    /// Continent `b`'s columns over the `w` blocks from block (x0, z0), its sea shelving off
    /// beyond its square.
    fn area_of(&self, b: &Built, x0: i32, z0: i32, w: usize) -> Area {
        // In the continent's own coordinates (its origin is chunk-aligned).
        let mut area = generate_area(&b.continent, &b.settings, x0 - b.ox, z0 - b.oz, w, w);
        self.shelve(&mut area, b.size);
        area
    }

    /// The `n` × `n` chunks from (cx0, cz0) planned from continent `b` alone (options `o`), from its
    /// `area` over the `w` blocks from block (x0, z0) (the chunks and their margin).
    #[allow(clippy::too_many_arguments)]
    fn plan_on(
        &self,
        b: &Built,
        cx0: i32,
        cz0: i32,
        n: i32,
        o: &PlanOptions,
        x0: i32,
        z0: i32,
        w: usize,
        area: &mut Area,
    ) -> Tile {
        let (lx0, lz0) = (x0 - b.ox, z0 - b.oz);
        let (lx1, lz1) = (lx0 + w as i32 - 1, lz0 + w as i32 - 1);
        let sites: Vec<&Site> = b.sites.iter().filter(|s| s.touches(lx0, lz0, lx1, lz1)).collect();
        let mut tile = plan_tile_with(
            Some(&b.continent),
            &b.settings,
            self.sea,
            area,
            cx0 - b.ox / 16,
            cz0 - b.oz / 16,
            n,
            n,
            o,
            &sites,
        );
        tile.shift(b.ox / 16, b.oz / 16);
        tile
    }

    /// Beyond the square [0, size)² the continent's sea (its edge repeated) slopes down to the
    /// open floor over the shelf, always under water.
    fn shelve(&self, a: &mut Area, size: i32) {
        for k in 0..a.w * a.h {
            let (x, z) = (a.x0 + (k % a.w) as i32, a.z0 + (k / a.w) as i32);
            let dx = (-x).max(x - (size - 1)).max(0);
            let dz = (-z).max(z - (size - 1)).max(0);
            if dx == 0 && dz == 0 {
                continue;
            }
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            let t = smoothstep(0.0, self.shelf, d);
            // The world position, for the floor's noise: the area is in the continent's own.
            let floor = self.open_floor(x as f32, z as f32);
            let top = (a.top[k] + (floor - a.top[k]) * t).min(self.sea - 2.0 - 4.0 * t);
            a.top[k] = top.round();
            a.water[k] = self.sea;
            if t > 0.5 {
                a.mat[k] = 5; // gravel
                a.soil[k] = 2;
            }
        }
    }

    /// An area of open sea: gravel floor, temperate water.
    fn open_area(&self, x0: i32, z0: i32, w: usize) -> Area {
        let n = w * w;
        let mut top = vec![0.0; n];
        for (k, t) in top.iter_mut().enumerate() {
            *t = self.open_floor((x0 + (k % w) as i32) as f32, (z0 + (k / w) as i32) as f32).round();
        }
        let mut climate = vec![0u8; 2 * n];
        for c in climate.chunks_mut(2) {
            c[0] = (12 + 64) as u8;
            c[1] = (1000 / 16) as u8;
        }
        Area {
            x0,
            z0,
            w,
            h: w,
            stride: 1,
            top,
            water: vec![self.sea; n],
            mat: vec![5; n],
            soil: vec![2; n],
            climate,
            above_snowline: vec![false; n],
            held: vec![0; n],
            stats: AreaStats {
                ms: 0.0,
                min_y: 0.0,
                max_y: 0.0,
                water_fraction: 1.0,
                partial_fraction: 0.0,
                mean_slope_deg: 0.0,
                held_fraction: 0.0,
                lifted_fraction: 0.0,
            },
        }
    }

    /// Chunk (cx, cz) into `out` (`height` × 256 state indices, y then z then x) and its
    /// biomes (16, z then x, per 4 × 4 columns). Returns the y above its highest block.
    pub fn chunk(&self, cx: i32, cz: i32, out: &mut [u32], biomes: &mut [u8; 16]) -> i32 {
        let t = self.tile(cx.div_euclid(TILE_CHUNKS), cz.div_euclid(TILE_CHUNKS));
        *biomes = t.chunk_biomes(cx, cz);
        t.chunk_states(cx, cz, self.min_y, self.height, out)
    }

    /// Chunk (cx, cz)'s biomes by 4 × 4 × 4 blocks from the world's bottom up (y, then z, then x).
    pub fn biomes3d(&self, cx: i32, cz: i32) -> Vec<u8> {
        self.tile(cx.div_euclid(TILE_CHUNKS), cz.div_euclid(TILE_CHUNKS)).chunk_biomes3d(
            cx,
            cz,
            self.min_y,
            self.height,
        )
    }

    /// Chunk (cx, cz)'s biomes alone: 16 indices into `BIOMES`, z then x, one per 4 × 4 columns.
    pub fn biomes(&self, cx: i32, cz: i32) -> [u8; 16] {
        self.tile(cx.div_euclid(TILE_CHUNKS), cz.div_euclid(TILE_CHUNKS)).chunk_biomes(cx, cz)
    }

    /// Block column (x, z): the y above its ground, and the water's surface, if any.
    pub fn ground(&self, x: i32, z: i32) -> (i32, Option<i32>) {
        let (cx, cz) = (x.div_euclid(16), z.div_euclid(16));
        self.tile(cx.div_euclid(TILE_CHUNKS), cz.div_euclid(TILE_CHUNKS)).ground(x, z)
    }

    /// Where players first appear: dry land nearest the spawn continent's best spot (on its
    /// largest river, away from the coast).
    pub fn spawn(&self) -> [i32; 3] {
        self.landing(0, 0)
    }

    /// Where to land on cell (i, j)'s continent: dry ground nearest its focus (its middle as
    /// its layout has it); without a continent there, the world's origin at the sea.
    pub fn landing(&self, i: i32, j: i32) -> [i32; 3] {
        let p = self.world.cell(i, j);
        let Some(b) = p.as_ref().and_then(|p| self.built(p)) else {
            return [0, self.sea as i32 + 1, 0];
        };
        let [fx, fz] = b.continent.stats.focus;
        let (x0, z0) = (b.ox + fx as i32, b.oz + fz as i32);
        // Outward in rings until a dry column turns up.
        for r in (0..512).step_by(4) {
            for k in 0..(8 * r.max(1)) {
                let a = k as f32 / (8 * r.max(1)) as f32 * std::f32::consts::TAU;
                let (x, z) = (x0 + (r as f32 * a.cos()) as i32, z0 + (r as f32 * a.sin()) as i32);
                if let (y, None) = self.ground(x, z) {
                    if y > self.sea as i32 {
                        return [x, y, z];
                    }
                }
            }
        }
        [x0, self.sea as i32 + 1, z0]
    }

    /// Cell (i, j)'s continent, built (and kept), and which recipe it is, if one stands there.
    pub fn built_cell(&self, i: i32, j: i32) -> Option<(Arc<Built>, usize)> {
        let p = self.world.cell(i, j)?;
        Some((self.built(&p)?, p.recipe))
    }

    /// As [`built_cell`](Self::built_cell), only if the cell holds recipe `k` (nothing is built otherwise).
    pub fn built_cell_if(&self, i: i32, j: i32, k: usize) -> Option<(Arc<Built>, usize)> {
        let p = self.world.cell(i, j).filter(|p| p.recipe == k)?;
        Some((self.built(&p)?, k))
    }

    /// The recipes' names, by index.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Cell (i, j)'s continent's square in the world, if one stands there: its x and z
    /// (chunk-aligned, as its blocks are placed) and side (blocks).
    pub fn square(&self, i: i32, j: i32) -> Option<(i32, i32, i32)> {
        let p = self.world.cell(i, j)?;
        let b = self.built(&p)?;
        Some((b.ox, b.oz, b.size))
    }

    /// The world laid out.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Builds (and keeps) the continents whose squares come within `r` blocks of block (x, z),
    /// nearest first, `most` at most: ahead of a player sailing toward them, so their first chunks
    /// don't wait the second or two a build takes. Returns how many were built just now.
    pub fn prepare(&self, x: f32, z: f32, r: f32, most: usize) -> usize {
        let mut built = 0;
        for p in self.world.within(x - r, z - r, x + r, z + r, most.min(KEEP_CONTINENTS / 2)) {
            if !self.continents.has((p.cell[0], p.cell[1])) {
                self.built(&p);
                built += 1;
            }
        }
        built
    }

    /// The continents whose squares reach into a block rectangle (as `World::within`).
    pub fn layout(&self, x0: f32, z0: f32, x1: f32, z1: f32, limit: usize) -> Vec<Placed> {
        self.world.within(x0, z0, x1, z1, limit)
    }

    /// The recipes mixed into cell (i, j)'s continent ([`World::partners`]): none where no
    /// continent stands, or in a world of one biome per continent.
    pub fn partners(&self, i: i32, j: i32) -> Vec<usize> {
        self.world.cell(i, j).map_or_else(Vec::new, |p| self.world.partners(&p))
    }

    /// A thumbnail of cell (i, j)'s continent, `w` pixels across (RGBA), and its peak.
    pub fn preview_cell(&self, i: i32, j: i32, w: usize) -> Option<(Vec<u8>, f32)> {
        let p = self.world.cell(i, j)?;
        let pv = preview(&self.world.settings(&p), w, &|| false)?;
        Some((pv.rgba, pv.peak_y))
    }

    /// A thumbnail of a continent of recipe `k` rolled with `seed`, at the world's scale.
    pub fn preview_recipe(&self, k: usize, seed: u32, w: usize) -> Option<(Vec<u8>, f32, f32)> {
        let r = self.world.recipes.get(k)?;
        let s = self.world.rules.roll(r, seed);
        let pv = preview(&s, w, &|| false)?;
        Some((pv.rgba, pv.peak_y, s.continent.size_blocks))
    }

    /// What travelling in the world is like: the typical continent's side and the typical sea
    /// to its nearest neighbour, in blocks ([`World::travel`], asked for the cells within 6 of
    /// the spawn).
    pub fn travel(&self) -> Travel {
        self.world.travel(6)
    }

    /// The world's grid pitch (blocks).
    pub fn pitch(&self) -> f32 {
        self.world.pitch()
    }

    /// Block column (x, z)'s animals: its continent's biome's fauna (the region's, if it has
    /// several) as spawn entries, with a key that is the same wherever the fauna is (its recipe
    /// and region; on a continent of mixed biomes, the recipe the region's biome is of, whose
    /// fauna is the same on every continent). None on the open sea, or where the biome has no
    /// fauna (vanilla's by biome).
    pub fn fauna(&self, x: i32, z: i32) -> Option<(i64, Vec<terrain_core::fauna::Spawn>)> {
        let (p, b) = self.continent_at(x, z)?;
        let biomes = b.continent.region_biomes(&b.settings);
        let k = if biomes.len() > 1 {
            b.continent.region_at((x - b.ox) as f32, (z - b.oz) as f32).min(biomes.len() - 1)
        } else {
            0
        };
        let spawns = terrain_core::fauna::spawns(&biomes.get(k)?.fauna);
        let key = match b.continent.region_palette.get(k).copied().flatten().and_then(|i| b.kinds.get(i)) {
            Some(&kind) if b.kinds.len() > 1 => (kind as i64) << 10,
            _ => ((p.recipe as i64) << 10) | k as i64,
        };
        (!spawns.is_empty()).then_some((key, spawns))
    }

    /// Chunk (cx, cz)'s structures' block entity data and entities, as JSON: `{"be": [[x, y, z,
    /// snbt], ...], "entities": [[x, y, z, id, snbt], ...]}`.
    pub fn marks(&self, cx: i32, cz: i32) -> String {
        let t = self.tile(cx.div_euclid(TILE_CHUNKS), cz.div_euclid(TILE_CHUNKS));
        let (be, ents) = t.chunk_marks(cx, cz);
        let be: Vec<serde_json::Value> = be.iter().map(|(p, s)| serde_json::json!([p[0], p[1], p[2], s])).collect();
        let ents: Vec<serde_json::Value> =
            ents.iter().map(|(p, id, s)| serde_json::json!([p[0], p[1], p[2], id, s])).collect();
        serde_json::json!({ "be": be, "entities": ents }).to_string()
    }

    /// The structures within `r` blocks of block (x, z), nearest first: each one's kind (id and
    /// name), centre (x, y, z) and the columns it covers (x0, z0, x1, z1, inclusive), in the
    /// world's coordinates.
    pub fn sites_near(&self, x: i32, z: i32, r: i32) -> Vec<SiteAt> {
        let lib = mc_export::structures::library();
        let mut out = Vec::new();
        for p in self.world.within((x - r) as f32, (z - r) as f32, (x + r) as f32, (z + r) as f32, 9) {
            let Some(b) = self.built(&p) else { continue };
            for s in &b.sites {
                let (wx, wz) = (s.center[0] + b.ox, s.center[1] + b.oz);
                let bounds = [s.bounds[0] + b.ox, s.bounds[1] + b.oz, s.bounds[2] + b.ox, s.bounds[3] + b.oz];
                // Near if any of it is.
                let (dx, dz) = ((bounds[0] - x).max(x - bounds[2]).max(0), (bounds[1] - z).max(z - bounds[3]).max(0));
                if dx <= r && dz <= r {
                    let k = &lib.kinds[s.kind];
                    out.push(SiteAt { id: k.id.clone(), name: k.name.clone(), at: [wx, s.y, wz], bounds });
                }
            }
        }
        out.sort_by_key(|s| (s.at[0] - x).pow(2) as i64 + (s.at[2] - z).pow(2) as i64);
        out
    }

    /// The caves of the region at block (x, z) (its biome's), if a continent is there.
    pub fn caves_at(&self, x: i32, z: i32) -> Option<terrain_core::CaveRules> {
        let (_, b) = self.continent_at(x, z)?;
        let biomes = b.continent.region_biomes(&b.settings);
        let k = b.continent.region_at((x - b.ox) as f32, (z - b.oz) as f32).min(biomes.len().checked_sub(1)?);
        Some(biomes[k].caves.clone())
    }

    /// What is at block (x, z), for the debug screen: the continent's name and cell, and on a
    /// continent of mixed biomes the types mixed in and the one whose region this is.
    pub fn describe(&self, x: i32, z: i32) -> String {
        let name = |k: usize| self.names.get(k).map_or("?", |s| s.as_str());
        match self.continent_at(x, z) {
            Some((p, b)) => {
                // On a continent of mixed biomes, which are mixed in and whose region this is.
                let mixed = if b.kinds.len() > 1 {
                    let partners: Vec<&str> = b.kinds[1..].iter().map(|&k| name(k)).collect();
                    let k = b.continent.region_at((x - b.ox) as f32, (z - b.oz) as f32);
                    let here = b.continent.region_palette.get(k).copied().flatten().and_then(|i| b.kinds.get(i));
                    format!(" with {}, {} here", partners.join(" and "), here.map_or("?", |&k| name(k)))
                } else {
                    String::new()
                };
                format!("{}{mixed} (cell {}, {}, seed {})", name(p.recipe), p.cell[0], p.cell[1], p.seed)
            }
            None => "open sea".into(),
        }
    }
}

/// Every block state's command string, by index.
pub fn state_string(i: usize) -> String {
    if i < state_count() {
        State::from_index(i).to_command_string()
    } else {
        String::new()
    }
}

/// Every biome's name, by index.
pub fn biome_name(i: usize) -> &'static str {
    BIOMES.get(i).copied().unwrap_or("minecraft:plains")
}

/// A biome's index by name (for tests).
pub fn biome_of(name: &str) -> u8 {
    biome_index(name)
}

/// The deepest the game's world goes (the exporter's, which the mod's dimension matches).
pub const WORLD_MIN_Y: i32 = MIN_Y;

#[cfg(test)]
mod tests {
    use super::*;

    /// A species changed in the tuner's tree lab grows in the game as the tuner shows it (the
    /// built-in ones are within every limit but their climate's), while one a file says is a
    /// kilometre tall, with rings of branches a hair apart, is held to the sliders' limits, and a
    /// file can't bring more species than anyone makes.
    #[test]
    fn species_from_a_file_are_held_to_the_sliders_limits() {
        let builtin = terrain_core::flora::builtin_species();
        assert_eq!(species_within_limits(builtin.clone()), builtin);
        let mut giant = builtin[0].clone();
        giant.shape.height_m = 1000.0;
        giant.shape.whorl_m = 0.0001;
        giant.shape.warm_c = 46.0;
        let held = species_within_limits(vec![giant; MAX_SPECIES + 10]);
        assert_eq!(held.len(), MAX_SPECIES);
        assert_eq!(held[0].shape.height_m, 80.0);
        assert_eq!(held[0].shape.whorl_m, 0.2);
        assert_eq!(held[0].shape.warm_c, 46.0);
    }
}
