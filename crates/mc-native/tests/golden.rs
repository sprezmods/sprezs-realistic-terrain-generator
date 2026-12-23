//! Fingerprints of whole worlds, so a change that isn't meant to alter generation can prove it
//! didn't.
//!
//! For each world this records where the player appears, the nearest structures, a digest of
//! everything in the chunks round the spawn and round those structures (their blocks and biomes
//! by name, as a save keeps them, and their structures' block entities and entities), and digests
//! of the far view's ground and trees there. The worlds are of two kinds.
//!
//! The worlds players have are recorded in `tests/golden/frozen.txt`. Their definitions are kept
//! in `tests/golden/frozen/` as saves keep them (`terraintool/world.json`): new worlds of this
//! version, and definitions in the forms earlier versions wrote, read as the mod reads a kept one;
//! and from the blocky one, a world of one continent of each type (round its spawn and its nearest
//! structure). With them are the libraries every world shares, which no definition holds: each
//! tree species as it grows, each ground plant, the trees saplings grow, and each structure
//! template and kind. A save holds chunks made by the version that made them, and the chunks made
//! later have to meet them without a seam, so these fingerprints never change. When one does, the
//! change alters existing worlds: undo that part of it. Changing generation on purpose needs
//! agreeing in an issue first, and a new `generation` so that worlds already made keep what they
//! had; the new worlds of that generation are then added to `tests/golden/frozen/`.
//!
//! New worlds, made from this version's built-in continents (as a new world is made today, and as
//! a definition that names none reads), are recorded in `tests/golden/new-worlds.txt`. Adding
//! content on purpose (a continent type, a biome, a plant, a tree species, a structure), or retuning
//! a built-in continent's blueprint, changes these, and no world already made: then record them
//! again with
//!
//! ```text
//! SRTG_RECORD_NEW_WORLDS=1 cargo test --release -p mc-native --test golden
//! ```
//!
//! and say so in the pull request. The same run records frozen fingerprints of anything new (a
//! world added to `tests/golden/frozen/`, a tree species, a plant, a structure template or kind),
//! and only when every recorded one still holds; it never changes or removes one.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;

use rayon::prelude::*;

use mc_export::blocks::{state_count, BIOMES};
use terrain_core::flora::{grow_variant, VBlock, VanillaTrees, Voxel, SIZES, VARIANTS};
use terrain_native::{builtin_world_json, state_string, Gen, WorldDef, LOD_INTS, NEWEST_GENERATION, TREE_INTS};

/// The world's height in the game: the mod's dimension is 1088 blocks tall from y -64.
const MIN_Y: i32 = -64;
const HEIGHT: i32 = 1088;
/// How far from the spawn structures are looked for (blocks).
const SITE_REACH: i32 = 6000;

/// FNV-1a over 32-bit words, as `examples/chunk_bench.rs` digests its chunks.
struct Digest(u64);

impl Digest {
    fn new() -> Digest {
        Digest(0xCBF2_9CE4_8422_2325)
    }

    fn words(&mut self, words: impl IntoIterator<Item = u32>) {
        for w in words {
            self.0 = (self.0 ^ w as u64).wrapping_mul(0x0100_0000_01B3);
        }
    }

    fn text(&mut self, s: &str) {
        self.words(s.bytes().map(u32::from).chain(std::iter::once(u32::MAX)));
    }
}

/// The names the generator's numbers stand for: every block state's as the game's commands write
/// it (`minecraft:oak_log[axis=x]`), and every biome's id.
struct Names {
    states: Vec<String>,
    biomes: Vec<String>,
}

fn names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| Names {
        states: (0..state_count()).map(state_string).collect(),
        biomes: BIOMES.iter().map(|b| b.to_string()).collect(),
    })
}

/// A digest's own numbers for the names it meets: each name gets the next number the first time
/// it turns up, and the names go into the digest after everything else, in that order. So the
/// digest says which block or biome is where by name, as a save keeps them, and stays the same
/// when the generator numbers its states or biomes differently. Two of the generator's numbers
/// with one name (the same block, as the game reads it) get the same number here.
struct Palette<'a> {
    /// The names, by the generator's numbers.
    names: &'a [String],
    /// Each of the generator's numbers' own number here, `u32::MAX` until it turns up.
    by_number: Vec<u32>,
    by_name: HashMap<&'a str, u32>,
    /// The names in the order they turned up.
    order: Vec<&'a str>,
}

impl<'a> Palette<'a> {
    fn new(names: &'a [String]) -> Palette<'a> {
        Palette { names, by_number: vec![u32::MAX; names.len()], by_name: HashMap::new(), order: Vec::new() }
    }

    /// The own number of what the generator numbers `n`.
    fn local(&mut self, n: u32) -> u32 {
        let known = self.by_number[n as usize];
        if known != u32::MAX {
            return known;
        }
        let name = self.names[n as usize].as_str();
        let next = self.order.len() as u32;
        let local = *self.by_name.entry(name).or_insert(next);
        if local == next {
            self.order.push(name);
        }
        self.by_number[n as usize] = local;
        local
    }

    /// As [`Palette::local`], with a negative number (none) as `u32::MAX`.
    fn local_or_none(&mut self, n: i32) -> u32 {
        if n < 0 {
            u32::MAX
        } else {
            self.local(n as u32)
        }
    }

    /// The names met, in the order they turned up, into `d`.
    fn digest(&self, d: &mut Digest) {
        d.words(std::iter::once(self.order.len() as u32));
        for name in &self.order {
            d.text(name);
        }
    }
}

/// Where a far-view column (`LOD_INTS` ints, see `Gen::lod`) holds block states' numbers (-1 for
/// none), and where its biome's.
const LOD_STATES: [usize; 6] = [1, 4, 5, 6, 11, 12];
const LOD_BIOME: usize = 8;
/// Where a far tree (`TREE_INTS` ints, see `Gen::trees`) holds block states' numbers: its
/// foliage's and its wood's.
const TREE_STATES: [usize; 2] = [7, 8];

/// The far view's ground: its columns and their runs (three ints each, the third a block state),
/// the states and biomes by name.
fn far_ground_digest(columns: &[i32], runs: &[i32]) -> u64 {
    let (mut states, mut biomes) = (Palette::new(&names().states), Palette::new(&names().biomes));
    let mut d = Digest::new();
    d.words(columns.iter().enumerate().map(|(k, &v)| match k % LOD_INTS {
        f if LOD_STATES.contains(&f) => states.local_or_none(v),
        LOD_BIOME => biomes.local(v as u32),
        _ => v as u32,
    }));
    d.words(runs.iter().enumerate().map(|(k, &v)| if k % 3 == 2 { states.local(v as u32) } else { v as u32 }));
    states.digest(&mut d);
    biomes.digest(&mut d);
    d.0
}

/// The far view's trees, their foliage and wood by name.
fn far_trees_digest(trees: &[i32]) -> u64 {
    let mut states = Palette::new(&names().states);
    let mut d = Digest::new();
    d.words(trees.iter().enumerate().map(|(k, &v)| {
        if TREE_STATES.contains(&(k % TREE_INTS)) {
            states.local(v as u32)
        } else {
            v as u32
        }
    }));
    states.digest(&mut d);
    d.0
}

/// A new world's definition as the mod writes it into the save today: the built-in world, what
/// `ContinentsSettings.forNewWorld` adds where it isn't said, and the terrain picked on the
/// Customize screen. It changes as the built-in continents do.
fn new_world(terrain: &str) -> WorldDef {
    new_world_with(terrain, false)
}

/// As [`new_world`], with Customize's *Biomes* set to Mixed if `mixed`.
fn new_world_with(terrain: &str, mixed: bool) -> WorldDef {
    let mut def: serde_json::Value = serde_json::from_str(&builtin_world_json()).unwrap();
    let o = def.as_object_mut().unwrap();
    if mixed {
        o["rules"]["mixed_biomes"] = 1.0.into();
    }
    o.entry("structures").or_insert_with(|| serde_json::json!({ "enabled": true, "rates": {} }));
    let rules = o.entry("rules").or_insert_with(|| serde_json::json!({})).as_object_mut().unwrap();
    rules.entry("heights_follow_scale").or_insert_with(|| 1.0.into());
    rules.entry("coast_spacing").or_insert_with(|| 1.0.into());
    o.entry("generation").or_insert_with(|| NEWEST_GENERATION.into());
    o.insert("terrain".into(), terrain.into());
    if terrain == "vanilla" {
        o.entry("vanilla_trees").or_insert_with(|| "leafy".into());
    }
    serde_json::from_value(def).unwrap()
}

/// The new worlds fingerprinted, made from this version's built-in continents: a name, the game's
/// seed and the definition.
fn new_worlds() -> Vec<(String, i64, WorldDef)> {
    vec![
        // A definition that says nothing: the built-in continents, no structures, the first
        // generation, smooth terrain.
        ("bare".into(), 1907, WorldDef::default()),
        // The same with the second generation (beaches, cave biomes, ravines, flooded caves).
        ("bare-gen1".into(), 1907, WorldDef { generation: 1, ..Default::default() }),
        // New worlds, one of each terrain.
        ("smooth".into(), 1907, new_world("smooth")),
        ("blocky".into(), 1907, new_world("blocky")),
        ("vanilla".into(), 1907, new_world("vanilla")),
        // And one of continents of mixed biomes.
        ("mixed".into(), 1907, new_world_with("blocky", true)),
    ]
}

/// The worlds players have, by the file in `tests/golden/frozen/` that keeps the definition, and
/// the seeds each is fingerprinted with.
const FROZEN: [(&str, &[i64]); 14] = [
    // New worlds of 1.0 (generation 1), as the mod writes them into a save
    // (`TerrainWorld.definition`): each terrain, and one with vanilla's structures (on seed 3 they
    // move the nearest of the world's own).
    ("1.0-smooth", &[1907]),
    ("1.0-blocky", &[1907, 42]),
    ("1.0-vanilla", &[1907]),
    ("1.0-vanilla-structures", &[3]),
    // A new world of vanilla blocks of 1.0.1 (generation 2), its trees without fences.
    ("1.0.1-vanilla", &[1907]),
    // In the forms earlier versions wrote, without the keys that came after them (the continents
    // are this version's), none saying its terrain: before structures (0.20); before small
    // continents' land was lowered (0.23), with vanilla's structures not fitted to the land, on
    // small continents (on seed 1 fitting them would move the nearest structure); before continents
    // were spaced by their coasts (0.25), on small continents too; before the first generation
    // (0.26); and with vanilla's structures fitted, before the ground was eased to them smooth
    // (`fit_smooth`, after 0.27.0).
    ("before-0.20", &[1907]),
    ("0.22", &[1]),
    ("0.24", &[1907]),
    ("0.25", &[1907]),
    ("0.27", &[3]),
    // New worlds of generation 2, as the mod writes them: one biome to a continent (which
    // generates as generation 1 did), continents of mixed biomes on two seeds, and a single
    // continent of mixed biomes (the others mixed into it, though only its type is on).
    ("gen2-one-biome", &[1907]),
    ("gen2-mixed", &[1907, 42]),
    ("gen2-mixed-one-continent", &[1907]),
    // A new world of generation 3 that starts on the Himalayas, whose bare rock has the biome of
    // the snow round it above the snowline and of the ground round it below. Seed 1 puts more of
    // the rock above it in the chunks fingerprinted than 1907 does.
    ("gen3-himalayas", &[1907, 1]),
];

/// Where the fingerprints and the frozen definitions are kept.
fn golden(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden").join(file)
}

/// A frozen world's definition, as kept in its save.
fn kept_definition(name: &str) -> String {
    let path = golden("frozen").join(format!("{name}.json"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A kept definition as the mod opens it (`ContinentsSettings.asKept`): one that doesn't say
/// whether small continents' land is lowered (0.23) or continents are spaced by their coasts
/// (0.25) was made before they were, and has neither.
fn as_kept(text: &str) -> WorldDef {
    let mut def: serde_json::Value = serde_json::from_str(text).expect("a definition");
    let o = def.as_object_mut().expect("a definition is an object");
    if !o.get("rules").is_some_and(|r| r.is_object()) {
        o.insert("rules".into(), serde_json::json!({}));
    }
    let rules = o["rules"].as_object_mut().unwrap();
    for rule in ["heights_follow_scale", "coast_spacing"] {
        rules.entry(rule).or_insert_with(|| 0.0.into());
    }
    serde_json::from_value(def).expect("a definition the generator reads")
}

/// The frozen worlds, each with each of its seeds: a name, the seed and the definition.
fn frozen_worlds() -> Vec<(String, i64, WorldDef)> {
    let mut files: Vec<String> = std::fs::read_dir(golden("frozen"))
        .expect("tests/golden/frozen")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let mut listed: Vec<String> = FROZEN.iter().map(|(name, _)| name.to_string()).collect();
    listed.sort();
    assert_eq!(files, listed, "every definition in tests/golden/frozen is fingerprinted, by FROZEN in golden.rs");
    FROZEN
        .iter()
        .flat_map(|&(name, seeds)| {
            seeds.iter().map(move |&seed| (name.to_string(), seed, as_kept(&kept_definition(name))))
        })
        .collect()
}

/// Of a world players have of one continent, each continent type's: the definition of
/// `1.0-blocky` with the world's continent alone in the sea and only that type's weight left, as
/// Customize writes it (`one_continent`, and each type's share). The name says which.
fn one_continent_worlds() -> Vec<(String, i64, WorldDef)> {
    let def: serde_json::Value = serde_json::from_str(&kept_definition("1.0-blocky")).expect("a definition");
    let types: Vec<String> = def["recipes"]
        .as_array()
        .expect("recipes")
        .iter()
        .map(|r| r["name"].as_str().expect("a name").to_string())
        .collect();
    types
        .iter()
        .map(|one| {
            let mut def = def.clone();
            def["rules"]["one_continent"] = 1.0.into();
            for r in def["recipes"].as_array_mut().unwrap() {
                if r["name"] != one.as_str() {
                    r["weight"] = 0.0.into();
                }
            }
            (format!("1.0-blocky, one continent: {one}"), 1907, as_kept(&def.to_string()))
        })
        .collect()
}

/// Every world's fingerprint, made in parallel, in the order given: round the spawn and round the
/// `near` structures nearest it.
fn fingerprints(worlds: Vec<(String, i64, WorldDef)>, near: usize) -> Vec<String> {
    worlds
        .into_par_iter()
        .flat_map_iter(|(name, seed, def)| {
            // A world of continents with structures must have one near the spawn, or the test covers
            // none (a single continent may have none).
            let one = def.rules.as_ref().is_some_and(|r| r.one_continent >= 0.5);
            let structures = def.structures.as_ref().is_some_and(|s| s.enabled) && !one;
            fingerprint(&name, seed, &Gen::new(def, seed, MIN_Y, HEIGHT), near, structures, false)
        })
        .collect()
}

/// The chunks fingerprinted: the 3 x 3 round the spawn and round each of the `near` structures
/// nearest it.
fn chunks(g: &Gen, near: usize) -> Vec<(i32, i32)> {
    let [x, _, z] = g.spawn();
    let mut chunks = BTreeSet::new();
    let mut around = |x: i32, z: i32| {
        for dz in -1..=1 {
            for dx in -1..=1 {
                chunks.insert((x.div_euclid(16) + dx, z.div_euclid(16) + dz));
            }
        }
    };
    around(x, z);
    for site in g.sites_near(x, z, SITE_REACH).iter().take(near) {
        around(site.at[0], site.at[2]);
    }
    chunks.into_iter().collect()
}

/// Everything the generator puts in a chunk: its blocks (up to its highest: ground, caves, ores,
/// plants, trees and structures) and its biomes both ways, by name, its top, and its structures'
/// block entities and entities (`Gen::marks`, as the mod is handed them).
fn chunk_digest(g: &Gen, cx: i32, cz: i32, out: &mut [u32]) -> u64 {
    let mut biomes = [0u8; 16];
    let top = g.chunk(cx, cz, out, &mut biomes);
    let (mut states, mut kinds) = (Palette::new(&names().states), Palette::new(&names().biomes));
    let mut d = Digest::new();
    d.words(out[..((top - MIN_Y).max(0) * 256) as usize].iter().map(|&s| states.local(s)));
    d.words(g.biomes3d(cx, cz).iter().chain(biomes.iter()).map(|&b| kinds.local(b as u32)));
    d.words(std::iter::once(top as u32));
    d.text(&g.marks(cx, cz));
    states.digest(&mut d);
    kinds.digest(&mut d);
    d.0
}

/// A world's fingerprint, a line a fact: `name seed what where = value`, round the spawn and the
/// `near` structures nearest it. With `backwards` the chunks are asked for in the opposite order,
/// which must not matter.
fn fingerprint(name: &str, seed: i64, g: &Gen, near: usize, structures: bool, backwards: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let [x, y, z] = g.spawn();
    lines.push(format!("{name} {seed} spawn = {x} {y} {z}"));

    let sites = g.sites_near(x, z, SITE_REACH);
    assert!(!structures || !sites.is_empty(), "{name} {seed}: no structure within {SITE_REACH} blocks of the spawn");
    for (i, s) in sites.iter().take(near).enumerate() {
        lines.push(format!("{name} {seed} site {i} = {} at {} {} {}", s.id, s.at[0], s.at[1], s.at[2]));
    }
    // And every structure within reach: its kind, where it stands and the columns it covers.
    let mut d = Digest::new();
    for s in &sites {
        d.text(&s.id);
        d.words(s.at.iter().chain(&s.bounds).map(|&v| v as u32));
    }
    lines.push(format!("{name} {seed} sites = {} {:016x}", sites.len(), d.0));

    let mut out = vec![0u32; (HEIGHT * 256) as usize];
    let mut order = chunks(g, near);
    if backwards {
        order.reverse();
    }
    for (cx, cz) in order {
        lines.push(format!("{name} {seed} chunk {cx},{cz} = {:016x}", chunk_digest(g, cx, cz, &mut out)));
    }

    // The far view's ground 512 blocks square at 4 blocks a column, the 32 x 32 columns of whole
    // chunks at the spawn (the finest, with the runs of blocks over the ground), and its trees.
    let (x0, z0) = ((x.div_euclid(16) - 16) * 16, (z.div_euclid(16) - 16) * 16);
    let (mut columns, mut runs) = (vec![0i32; 128 * 128 * LOD_INTS], Vec::new());
    let mut far = |what: &str, x0: i32, z0: i32, n: usize, stride: i32| {
        g.lod(x0, z0, n, stride, &mut columns[..n * n * LOD_INTS], &mut runs);
        let digest = far_ground_digest(&columns[..n * n * LOD_INTS], &runs);
        lines.push(format!("{name} {seed} {what} {x0},{z0} = {digest:016x}"));
    };
    far("far-ground-by-4", x0, z0, 128, 4);
    far("far-ground-by-1", x.div_euclid(16) * 16 - 16, z.div_euclid(16) * 16 - 16, 32, 1);
    let mut trees = Vec::new();
    g.trees(x0, z0, 128, 4, &mut trees);
    lines.push(format!("{name} {seed} far-trees {x0},{z0} = {:016x}", far_trees_digest(&trees)));

    lines.sort();
    lines
}

/// The libraries every world shares, which a definition names by id but doesn't hold: a change
/// to one changes every world that has it. One fact each, by id, under `tests/golden/frozen.txt`
/// with the worlds players have: each tree species (its entry in `trees/species.json`, and every
/// tree it grows, in the mod's blocks and in vanilla's; its vanilla trees as generation 2 makes
/// them are a fact of their own), each ground plant (`plants/plants.json`),
/// the trees each sapling grows (`mod/common/src/main/resources/tree_library`), and each
/// structure template and kind (`library.bin`, by block name). Names players read are left out.
fn library_facts() -> Vec<String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut lines = Vec::new();

    // A library's entry as its file has it, but for the name players read.
    let entry = |e: &serde_json::Value| {
        let mut e = e.clone();
        e.as_object_mut().map(|o| o.remove("name"));
        e.to_string()
    };
    let listed = |file: &str| -> Vec<serde_json::Value> {
        let text = std::fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"))
    };

    let species: BTreeMap<String, String> =
        listed("trees/species.json").iter().map(|e| (e["id"].as_str().expect("an id").to_string(), entry(e))).collect();
    // A tree in vanilla blocks, into `d`.
    let vanilla = |d: &mut Digest, blocks: &[([i16; 3], VBlock)]| {
        for (p, block) in blocks {
            d.words(p.iter().map(|&c| c as i32 as u32));
            d.words(match *block {
                VBlock::Log(axis) => [0, axis as u32],
                VBlock::Bark => [1, 0],
                VBlock::Fence(faces) => [2, faces as u32],
                VBlock::Leaves(distance) => [3, distance as u32],
                VBlock::Cactus => [4, 0],
                VBlock::Sand => [5, 0],
                VBlock::Roots => [6, 0],
            });
        }
    };
    let grown: Vec<[String; 2]> = terrain_core::flora::builtin_species()
        .par_iter()
        .map(|sp| {
            let (mut d, mut pruned) = (Digest::new(), Digest::new());
            d.text(&species[&sp.id]);
            for class in 0..SIZES.len() {
                for open in [false, true] {
                    for v in 0..VARIANTS {
                        let t = grow_variant(sp, 1.0, 1.0, open, class, v);
                        d.words([t.height as u32, t.reach as u32]);
                        for (p, voxel) in &t.voxels {
                            d.words(p.iter().map(|&c| c as i32 as u32));
                            d.words(match *voxel {
                                Voxel::Wood { thickness, conn, diag } => {
                                    [0, thickness as u32, conn as u32, diag as u32]
                                }
                                Voxel::Log => [1, 0, 0, 0],
                                Voxel::Leaves { distance, facing } => [2, distance as u32, facing as u32, 0],
                                Voxel::Cactus { conn, thin } => [3, conn as u32, thin as u32, 0],
                            });
                        }
                        // The ways worlds of generation 0 and 1 make it.
                        for style in [VanillaTrees::Logs, VanillaTrees::Leafy, VanillaTrees::Fences] {
                            vanilla(&mut d, &t.vanilla(style));
                        }
                        // And leafy without fences, as worlds of generation 2 on make it.
                        vanilla(&mut pruned, &t.vanilla(VanillaTrees::Pruned));
                    }
                }
            }
            [
                format!("tree species {} = {:016x}", sp.id, d.0),
                format!("tree species {} from generation 2 = {:016x}", sp.id, pruned.0),
            ]
        })
        .collect();
    lines.extend(grown.into_iter().flatten());

    for plant in listed("plants/plants.json") {
        let mut d = Digest::new();
        d.text(&entry(&plant));
        lines.push(format!("plant {} = {:016x}", plant["id"].as_str().expect("an id"), d.0));
    }

    let saplings = root.join("mod/common/src/main/resources/tree_library");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&saplings)
        .unwrap_or_else(|e| panic!("{}: {e}", saplings.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for file in files {
        let grown: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let mut d = Digest::new();
        for variant in grown["variants"].as_array().expect("variants") {
            let palette: Vec<String> =
                variant["palette"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
            let mut names = Palette::new(&palette);
            let blocks: Vec<u32> =
                variant["blocks"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap() as u32).collect();
            d.words(
                blocks.chunks(4).flat_map(|b| [b[0], b[1], b[2], names.local(b[3])]).collect::<Vec<u32>>().into_iter(),
            );
            names.digest(&mut d);
        }
        lines.push(format!("sapling {} = {:016x}", grown["species"].as_str().expect("a species"), d.0));
    }

    let lib = mc_export::structures::library();
    for t in &lib.templates {
        let mut blocks = Palette::new(&lib.palette);
        let mut d = Digest::new();
        d.words(t.min.iter().chain(&t.size).map(|&v| v as u32));
        // Each cell's block, and the blocks it becomes turned one, two and three quarter turns.
        for &cell in &t.cells {
            for turns in 0..4 {
                d.words(std::iter::once(match cell {
                    0 => u32::MAX,
                    c => {
                        let mut p = c - 1;
                        for _ in 0..turns {
                            p = lib.turn[p as usize];
                        }
                        blocks.local(p as u32)
                    }
                }));
            }
        }
        for (at, data) in &t.marks {
            d.words(at.iter().map(|&v| v as u32));
            d.text(data);
        }
        for (at, id, data) in &t.entities {
            d.words(at.iter().map(|v| v.to_bits()));
            d.text(id);
            d.text(data);
        }
        for a in &t.anchors {
            d.text(&a.name);
            d.words(a.pos.iter().map(|&v| v as u32).chain([a.facing as u32]));
            d.text(a.role.as_deref().unwrap_or("-"));
        }
        for (at, p) in &t.piles {
            d.words(at.iter().map(|&v| v as u32).chain([blocks.local(*p as u32)]));
        }
        d.words(std::iter::once(t.foundation.map_or(u32::MAX, |f| blocks.local(f as u32))));
        let flat = |l: &mut dyn Iterator<Item = &i32>| l.map(|&v| v as u32).collect::<Vec<u32>>();
        for list in [
            flat(&mut t.pads.iter().flatten()),
            flat(&mut t.base.iter().flatten()),
            flat(&mut t.hill.iter().flatten()),
            flat(&mut t.earth.iter().flatten()),
        ] {
            d.words(std::iter::once(list.len() as u32).chain(list));
        }
        d.text(&t.kind);
        blocks.digest(&mut d);
        // A template used only from a later generation (a replacement shares its name with the
        // template it replaces) is a fact of its own: worlds already made never place it.
        match t.since {
            0 => lines.push(format!("structure template {} = {:016x}", t.name, d.0)),
            since => lines.push(format!("structure template {} from generation {since} = {:016x}", t.name, d.0)),
        }
    }
    for k in &lib.kinds {
        let mut d = Digest::new();
        for list in [&k.continents, &k.exclude] {
            d.words(std::iter::once(list.len() as u32));
            list.iter().for_each(|c| d.text(c));
        }
        let r = &k.rules;
        d.words([r.chance.to_bits(), r.min, r.per_km2.to_bits(), r.per_km_coast.to_bits(), r.max, r.spacing.to_bits()]);
        for text in [&k.site, &k.layout, &k.fit, &k.edge] {
            d.text(text);
        }
        // Its templates and style as the worlds made so far have them: a template added to it
        // for a later generation leaves those worlds as they were (`Kind::in_generation`).
        let templates: Vec<usize> = k.templates.iter().copied().filter(|&t| lib.templates[t].since == 0).collect();
        d.words(std::iter::once(templates.len() as u32));
        templates.iter().for_each(|&t| d.text(&lib.templates[t].name));
        d.text(&without_later_templates(&k.raw_style, lib).to_string());
        d.words(std::iter::once(k.since));
        lines.push(format!("structure kind {} = {:016x}", k.id, d.0));
    }
    lines
}

/// A kind's style without the names of templates that are used only from a later generation
/// than 0: as a list's entry (a name, or a list starting with one), they're taken out.
fn without_later_templates(v: &serde_json::Value, lib: &mc_export::structures::Library) -> serde_json::Value {
    use serde_json::Value;
    let later = |x: &Value| x.as_str().and_then(|n| lib.template(n)).is_some_and(|t| lib.templates[t].since > 0);
    match v {
        Value::Array(a) => Value::Array(
            a.iter()
                .filter(|x| !later(x) && !x.as_array().and_then(|p| p.first()).is_some_and(|f| later(f)))
                .map(|x| without_later_templates(x, lib))
                .collect(),
        ),
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, x)| (k.clone(), without_later_templates(x, lib))).collect())
        }
        other => other.clone(),
    }
}

/// Whether `s` is a block state as the game's commands write it: `namespace:path`, then its
/// properties, if any, as `[key=value,...]`.
fn well_formed(s: &str) -> bool {
    let word = |w: &str, more: &str| {
        !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || more.contains(c))
    };
    let (id, props) = match s.split_once('[') {
        Some((id, rest)) => match rest.strip_suffix(']') {
            Some(props) => (id, Some(props)),
            None => return false,
        },
        None => (s, None),
    };
    let id_ok = id.split_once(':').is_some_and(|(ns, path)| word(ns, "_-.") && word(path, "_-./"));
    id_ok
        && props.is_none_or(|p| {
            p.split(',').all(|kv| kv.split_once('=').is_some_and(|(k, v)| word(k, "_") && word(v, "_")))
        })
}

/// The file's facts by what they are about (the text before ` = `).
fn facts(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (what, value) = l.split_once(" = ").unwrap_or_else(|| panic!("not a fact: {l}"));
            (what.to_string(), value.to_string())
        })
        .collect()
}

/// Whether this run records new-world fingerprints (and frozen ones not yet recorded).
fn recording() -> bool {
    assert!(
        std::env::var_os("SRTG_BLESS").is_none(),
        "SRTG_BLESS records nothing: the fingerprints of worlds players have are never recorded again, \
         and new worlds' are recorded with SRTG_RECORD_NEW_WORLDS=1 (see the top of tests/golden.rs)"
    );
    std::env::var_os("SRTG_RECORD_NEW_WORLDS").is_some()
}

/// How the facts made differ from those kept: changed (what, was, now), kept but no longer made,
/// and made but not kept.
fn differences(
    kept: &BTreeMap<String, String>,
    made: &BTreeMap<String, String>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (mut changed, mut gone, mut new) = (Vec::new(), Vec::new(), Vec::new());
    for (what, value) in made {
        match kept.get(what) {
            Some(was) if was == value => {}
            Some(was) => changed.push(format!("  {what}: was {was}, now {value}")),
            None => new.push(format!("  {what} = {value}")),
        }
    }
    for what in kept.keys().filter(|w| !made.contains_key(*w)) {
        gone.push(format!("  {what}: recorded, no longer made"));
    }
    (changed, gone, new)
}

/// Writes `lines` into a fingerprint file under its header.
fn write(path: &PathBuf, header: &str, lines: &[String]) {
    let mut text = String::from(header);
    for line in lines {
        writeln!(text, "{line}").unwrap();
    }
    std::fs::write(path, text).unwrap();
    println!("recorded {} facts in {}", lines.len(), path.display());
}

/// The worlds players have made, with this version and earlier ones, generate block for block
/// what they did: the chunks still to come in their saves have to meet the ones already there.
#[test]
fn worlds_players_have_are_block_for_block_what_they_were() {
    let started = std::time::Instant::now();
    let mut lines = fingerprints(frozen_worlds(), 2);
    lines.extend(fingerprints(one_continent_worlds(), 1));
    lines.extend(library_facts());
    println!("worlds players have and the libraries fingerprinted in {:.0} s", started.elapsed().as_secs_f64());
    let path = golden("frozen.txt");
    let kept = facts(&std::fs::read_to_string(&path).unwrap_or_default());
    let made = facts(&lines.join("\n"));
    assert_eq!(made.len(), lines.len(), "two fingerprints have one name");
    let (changed, gone, new) = differences(&kept, &made);
    assert!(
        changed.is_empty() && gone.is_empty(),
        "Worlds players already have would change: {} of the fingerprints in {} differ.\n{}\n\
         These stand for saves made by this version and earlier ones, whose chunks still to come \
         have to meet those already made. Your change alters existing worlds: stop. Undo the part \
         of it that does this. If changing generation is the point, it needs agreeing in an issue \
         first, and a new `generation` so that worlds already made keep what they had. Never \
         record these fingerprints again or edit them to make this pass.",
        changed.len() + gone.len(),
        path.display(),
        changed.iter().chain(&gone).cloned().collect::<Vec<_>>().join("\n")
    );
    if new.is_empty() {
        return;
    }
    assert!(
        recording(),
        "{} fingerprints in {} aren't recorded yet:\n{}\nThey are of something new (a world added to \
         tests/golden/frozen, a tree species, a plant, a structure template or kind). Record them with\n  SRTG_RECORD_NEW_WORLDS=1 cargo test --release -p mc-native --test golden",
        new.len(),
        path.display(),
        new.join("\n")
    );
    write(
        &path,
        "# Fingerprints of the worlds players have, written by tests/golden.rs and never changed:\n\
         # one that differs means the change alters existing worlds. See that file.\n",
        &lines,
    );
}

/// New worlds made from this version's built-in continents are what they were. These change when
/// content is added or retuned on purpose, and are then recorded again.
#[test]
fn new_worlds_are_what_they_were() {
    let lines = fingerprints(new_worlds(), 2);
    let path = golden("new-worlds.txt");
    if recording() {
        write(
            &path,
            "# Fingerprints of new worlds made from the built-in continents, written by tests/golden.rs.\n\
             # Recorded again when content is added or retuned on purpose: see that file.\n",
            &lines,
        );
        return;
    }
    let kept = facts(&std::fs::read_to_string(&path).unwrap_or_default());
    let made = facts(&lines.join("\n"));
    assert_eq!(made.len(), lines.len(), "two fingerprints have one name");
    let (changed, gone, new) = differences(&kept, &made);
    assert!(
        changed.is_empty() && gone.is_empty() && new.is_empty(),
        "New worlds made from the built-in continents differ: {} of the fingerprints in {}.\n{}\n\
         If you edited data on purpose (a blueprint's look, a new continent type, biome, plant, tree \
         species or structure), re-record them with\n  SRTG_RECORD_NEW_WORLDS=1 cargo test --release -p mc-native --test golden\n\
         and say so in your pull request. If you changed code, or didn't mean to change what new \
         worlds are like, fix the change.",
        changed.len() + gone.len() + new.len(),
        path.display(),
        changed.iter().chain(&gone).chain(&new).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// The fingerprints tell blocks and biomes apart by name, so every name must be one the game reads
/// as a block state (an id, then its properties), and no two biomes may share a name. Several of
/// the generator's states may share one (foliage whose way out from the trunk its block doesn't
/// keep, a structure's block that is also the ground's): the game reads them as the same block.
#[test]
fn every_block_and_biome_has_a_name_the_game_reads() {
    let bad: Vec<&String> = names().states.iter().filter(|s| !well_formed(s)).collect();
    assert!(bad.is_empty(), "block states the game can't read: {bad:?}");
    let biomes: BTreeSet<&String> = names().biomes.iter().collect();
    assert_eq!(biomes.len(), names().biomes.len(), "two biomes share a name: {:?}", names().biomes);
    assert!(names().biomes.iter().all(|b| well_formed(b)), "biomes: {:?}", names().biomes);
    assert!(well_formed("terraintool:oak_branch[conn=12,thickness=4]") && well_formed("minecraft:stone"));
    assert!(
        !well_formed("stone") && !well_formed("minecraft:oak_log[axis=]") && !well_formed("minecraft:oak_log[axis=x")
    );
}

/// Every generation this version makes has worlds players have among the frozen ones, so a new
/// generation can't come without the worlds it makes being kept from then on: add them to
/// `tests/golden/frozen/` (as the mod writes them) and to `FROZEN`.
#[test]
fn every_generation_has_frozen_worlds() {
    let kept: BTreeSet<u32> = FROZEN.iter().map(|(name, _)| as_kept(&kept_definition(name)).generation).collect();
    for generation in 0..=NEWEST_GENERATION {
        assert!(kept.contains(&generation), "no frozen world of generation {generation} in tests/golden/frozen");
    }
    assert!(kept.iter().all(|&g| g <= NEWEST_GENERATION), "a frozen world of a generation this version doesn't make");
}

/// Generation 2's continents of mixed biomes change nothing for a world that doesn't ask for them:
/// a blocky world of generation 2 with one biome to a continent is block for block the same world
/// at generation 1. And one of generation 1 that asks for mixed biomes keeps one biome to a
/// continent, as the versions it came from made it (they don't know the setting).
#[test]
fn generation_2_changes_nothing_for_a_world_of_one_biome_to_a_continent() {
    let world = |generation: u32, mixed: f32| {
        let mut def = as_kept(&kept_definition("1.0-blocky"));
        def.generation = generation;
        def.rules.as_mut().expect("rules").mixed_biomes = mixed;
        fingerprint("1.0-blocky", 1907, &Gen::new(def, 1907, MIN_Y, HEIGHT), 2, true, false)
    };
    let first = world(1, 0.0);
    for (generation, mixed) in [(2, 0.0), (1, 1.0)] {
        let other = world(generation, mixed);
        let differ: Vec<_> =
            first.iter().zip(&other).filter(|(a, b)| a != b).map(|(a, b)| format!("  {a}\n  {b}")).collect();
        assert!(
            differ.is_empty() && first.len() == other.len(),
            "generation {generation}, mixed biomes {mixed}: the world came out differently from generation 1's:\n{}",
            differ.join("\n")
        );
    }
}

/// Building the same world again, and asking for its chunks in the opposite order, gives the same
/// world. This catches anything that depends on the order a hash map happens to hold its entries
/// in (it differs from one map to the next), on which thread got there first, or on what was
/// generated before.
#[test]
fn a_world_built_twice_is_the_same_world() {
    let def = || as_kept(&kept_definition("1.0-blocky"));
    let first = fingerprint("1.0-blocky", 1907, &Gen::new(def(), 1907, MIN_Y, HEIGHT), 2, true, false);
    for again in 0..2 {
        let second = fingerprint("1.0-blocky", 1907, &Gen::new(def(), 1907, MIN_Y, HEIGHT), 2, true, again == 0);
        let differ: Vec<_> =
            first.iter().zip(&second).filter(|(a, b)| a != b).map(|(a, b)| format!("  {a}\n  {b}")).collect();
        assert!(
            differ.is_empty() && first.len() == second.len(),
            "the same world came out differently:\n{}",
            differ.join("\n")
        );
    }
}
