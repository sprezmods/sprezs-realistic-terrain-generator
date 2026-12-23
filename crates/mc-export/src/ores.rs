//! Ores, and pockets of other rock, underground: vanilla's overworld ores as 1.18 and later
//! place them (the same blobs, heights and numbers a chunk), with the bands that fill vanilla's
//! mountains stretched over ours, which stand up to three times as tall.
//!
//! A chunk's ores are worked out when it is filled, from its own and its eight neighbours'
//! attempts (a blob reaches at most 14 blocks from where it starts), each attempt seeded by its
//! chunk and its number, so a blob crossing a chunk's edge is the same blob on both sides
//! whichever chunk is filled first. Blobs replace only the rock vanilla's do (stone and its
//! varieties, deepslate and tuff): never sand, terracotta, ice, water or air. Emeralds grow only
//! under mountain biomes and cold bare rock, and the extra gold only under badlands, as in vanilla.
//!
//! Worlds from mod 0.26 (generation 1) have more, as real rock has it: copper under volcanic
//! ground (basalt, andesite, tuff), gold under granite, lapis under limestone, dolomite and
//! chalk, more coal under the low wet ground of plains and marshes; and vanilla's large veins
//! (`veins`): long winding tubes of copper ore in granite between Y 0 and 50, of iron ore in tuff
//! between −60 and −8, with now and then a block of raw ore.

use std::f64::consts::PI;

use terrain_core::noise::splitmix;

use crate::blocks::{Block, State};

/// The highest ground in any continent (the tallest peaks reach about Y 760): the stretched
/// bands run up to here.
const TOP: i32 = 768;

/// Where a rule's blobs start, in Y.
#[derive(Clone, Copy)]
enum Height {
    /// Evenly between the two.
    Uniform(i32, i32),
    /// Most often halfway between the two, tapering to none at either (vanilla's trapezoid
    /// without a plateau); either end may lie outside the world.
    Triangle(i32, i32),
}

/// Under which biomes, or which ground, a rule's blocks may go.
#[derive(Clone, Copy, PartialEq)]
enum Under {
    Any,
    /// Mountain biomes, and cold bare rock whatever its biome.
    Mountains,
    Badlands,
    /// Basalt, andesite or tuff ground.
    Volcanic,
    Granite,
    /// Limestone, dolomite or chalk.
    Limestone,
    /// Turf, moor, marsh or mud: plains and wetlands.
    Lowland,
}

/// What a rule places: an ore (its stone and deepslate forms) or another rock.
#[derive(Clone, Copy)]
enum Places {
    Ore(Block, Block),
    Rock(Block),
}

struct Rule {
    places: Places,
    /// Attempts a chunk (fractions by chance).
    per_chunk: f32,
    height: Height,
    /// Vanilla's ore size: about how many blocks a blob holds.
    size: u32,
    /// The chance that a block of it touching air is left out (vanilla's
    /// `discard_chance_on_air_exposure`: rare ores mostly stay buried).
    exposed_discard: f32,
    under: Under,
    /// The world generation it came in (see `PlanOptions::generation`).
    since: u32,
}

const fn ore(
    stone: Block,
    deep: Block,
    per_chunk: f32,
    height: Height,
    size: u32,
    exposed_discard: f32,
    under: Under,
) -> Rule {
    Rule { places: Places::Ore(stone, deep), per_chunk, height, size, exposed_discard, under, since: 0 }
}

/// An ore of worlds from mod 0.26, as the rock under the ground has it.
const fn by_rock(stone: Block, deep: Block, per_chunk: f32, height: Height, size: u32, under: Under) -> Rule {
    Rule { places: Places::Ore(stone, deep), per_chunk, height, size, exposed_discard: 0.0, under, since: 1 }
}

const fn rock(b: Block, per_chunk: f32, height: Height, size: u32) -> Rule {
    Rule { places: Places::Rock(b), per_chunk, height, size, exposed_discard: 0.0, under: Under::Any, since: 0 }
}

use Block::*;
use Height::{Triangle, Uniform};

/// Vanilla's placed features in vanilla's order (other rock first, then the ores over it).
/// Stretched to our mountains: the upper coal (vanilla 136 to 320, 30 a chunk), the upper iron
/// (80 to 384, peaking at 232, 90), the emeralds (−16 to 480, 100) and the gravel (to 320, 14),
/// each as dense where vanilla has them.
const RULES: [Rule; 31] = [
    rock(Dirt, 7.0, Uniform(0, 160), 33),
    rock(Gravel, 14.0 * 832.0 / 384.0, Uniform(-64, TOP), 33),
    rock(Granite, 1.0 / 6.0, Uniform(64, 128), 64),
    rock(Granite, 2.0, Uniform(0, 60), 64),
    rock(Diorite, 1.0 / 6.0, Uniform(64, 128), 64),
    rock(Diorite, 2.0, Uniform(0, 60), 64),
    rock(Andesite, 1.0 / 6.0, Uniform(64, 128), 64),
    rock(Andesite, 2.0, Uniform(0, 60), 64),
    rock(Tuff, 2.0, Uniform(-64, 0), 64),
    ore(CoalOre, DeepslateCoalOre, 30.0 * 632.0 / 184.0, Uniform(136, TOP), 17, 0.0, Under::Any),
    ore(CoalOre, DeepslateCoalOre, 20.0, Triangle(0, 192), 17, 0.5, Under::Any),
    ore(IronOre, DeepslateIronOre, 90.0 * 560.0 / 304.0, Triangle(80, 640), 9, 0.0, Under::Any),
    ore(IronOre, DeepslateIronOre, 10.0, Triangle(-24, 56), 9, 0.0, Under::Any),
    ore(IronOre, DeepslateIronOre, 10.0, Uniform(-64, 72), 4, 0.0, Under::Any),
    ore(CopperOre, DeepslateCopperOre, 16.0, Triangle(-16, 112), 10, 0.0, Under::Any),
    ore(GoldOre, DeepslateGoldOre, 50.0, Uniform(32, 256), 9, 0.0, Under::Badlands),
    ore(GoldOre, DeepslateGoldOre, 4.0, Triangle(-64, 32), 9, 0.5, Under::Any),
    ore(GoldOre, DeepslateGoldOre, 0.5, Uniform(-64, -48), 9, 0.5, Under::Any),
    ore(RedstoneOre, DeepslateRedstoneOre, 4.0, Uniform(-64, 15), 8, 0.0, Under::Any),
    ore(RedstoneOre, DeepslateRedstoneOre, 8.0, Triangle(-96, -32), 8, 0.0, Under::Any),
    ore(DiamondOre, DeepslateDiamondOre, 7.0, Triangle(-144, 16), 4, 0.5, Under::Any),
    ore(DiamondOre, DeepslateDiamondOre, 2.0, Uniform(-64, -4), 8, 0.5, Under::Any),
    ore(DiamondOre, DeepslateDiamondOre, 1.0 / 9.0, Triangle(-144, 16), 12, 0.7, Under::Any),
    ore(DiamondOre, DeepslateDiamondOre, 4.0, Triangle(-144, 16), 8, 1.0, Under::Any),
    ore(LapisOre, DeepslateLapisOre, 2.0, Triangle(-32, 32), 7, 0.0, Under::Any),
    ore(LapisOre, DeepslateLapisOre, 4.0, Uniform(-64, 64), 7, 1.0, Under::Any),
    ore(EmeraldOre, DeepslateEmeraldOre, 100.0 * 816.0 / 496.0, Triangle(-16, 800), 3, 0.0, Under::Mountains),
    // By the rock (worlds from 0.26).
    by_rock(CopperOre, DeepslateCopperOre, 12.0, Triangle(-16, 160), 12, Under::Volcanic),
    by_rock(GoldOre, DeepslateGoldOre, 5.0, Triangle(-32, 96), 9, Under::Granite),
    by_rock(LapisOre, DeepslateLapisOre, 5.0, Triangle(-24, 72), 7, Under::Limestone),
    by_rock(CoalOre, DeepslateCoalOre, 14.0, Uniform(0, 96), 17, Under::Lowland),
];

/// Vanilla's large veins (worlds from 0.26): a vein's rock round its ore, its ore, its raw block,
/// for copper then iron; as a [`ChunkOres`] entry after the rules'.
const VEIN_FIRST: u8 = RULE_COUNT + 1;
const VEIN_BLOCKS: [(Block, Block); 6] = [
    (Granite, Granite),
    (CopperOre, DeepslateCopperOre),
    (RawCopperBlock, RawCopperBlock),
    (Tuff, Tuff),
    (IronOre, DeepslateIronOre),
    (RawIronBlock, RawIronBlock),
];

fn rule(k: u8) -> &'static Rule {
    &RULES[k as usize]
}

const RULE_COUNT: u8 = RULES.len() as u8;

/// A small random number stream (splitmix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        splitmix(self.0)
    }

    /// In [0, 1).
    fn f64(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// In [0, n).
    fn below(&mut self, n: i32) -> i32 {
        if n <= 0 {
            0
        } else {
            (self.next() % n as u64) as i32
        }
    }
}

/// How far a blob of `size` reaches from where it starts (blocks).
fn reach(size: u32) -> i32 {
    (3.0 * size as f64 / 16.0 + 2.0).ceil() as i32
}

/// The attempts of rule `k` in chunk (ocx, ocz): each its own random stream and the column its
/// blob starts in; [`start_y`] draws its height from that stream next, then the blob's shape.
fn attempt_columns(seed: u32, k: u8, ocx: i32, ocz: i32) -> impl Iterator<Item = (Rng, i32, i32)> {
    let r = rule(k);
    let base = splitmix(splitmix(seed as u64 ^ 0x07E5_0000) ^ (ocx as u32 as u64) << 32 ^ ocz as u32 as u64)
        ^ (k as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
    let n = r.per_chunk.floor() as u32 + u32::from((Rng(base).f64() as f32) < r.per_chunk.fract());
    (0..n).map(move |a| {
        let mut rng = Rng(splitmix(base ^ (a as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        let x = ocx * 16 + rng.below(16);
        let z = ocz * 16 + rng.below(16);
        (rng, x, z)
    })
}

/// The height an attempt's blob starts at, from its stream.
fn start_y(r: &Rule, rng: &mut Rng) -> i32 {
    match r.height {
        Uniform(lo, hi) => lo + rng.below(hi - lo + 1),
        Triangle(lo, hi) => {
            let half = (hi - lo) / 2;
            lo + rng.below(half + 1) + rng.below(half + 1)
        }
    }
}

/// The attempts of rule `k` in chunk (ocx, ocz): each its own random stream, where its blob
/// starts, and that stream to shape the blob with.
#[cfg(test)]
fn attempts(seed: u32, k: u8, ocx: i32, ocz: i32) -> impl Iterator<Item = (Rng, i32, i32, i32)> {
    attempt_columns(seed, k, ocx, ocz).map(move |(mut rng, x, z)| {
        let y = start_y(rule(k), &mut rng);
        (rng, x, y, z)
    })
}

/// A chunk's ores and pockets of other rock: by block (y from [`crate::MIN_Y`], then z, then
/// x, as sections are), 0 for none or the rule's number + 1, the last rule's where blobs
/// overlap. Only what the rock there takes is placed (see [`apply`]).
pub(crate) struct ChunkOres {
    pub top: i32,
    rules: Vec<u8>,
}

impl ChunkOres {
    /// The rule (number + 1) at block (lx, y, lz) of the chunk, or 0.
    pub(crate) fn at(&self, lx: i32, y: i32, lz: i32) -> u8 {
        if y <= crate::MIN_Y || y >= self.top {
            return 0;
        }
        self.rules[((y - crate::MIN_Y) * 256 + lz * 16 + lx) as usize]
    }
}

/// Chunk (cx, cz)'s ores below `top`, from its own and its neighbours' attempts. `seed` is the
/// world's; `generation` its generation (rules and veins of later ones left out).
pub(crate) fn chunk_ores(cx: i32, cz: i32, seed: u32, top: i32, generation: u32) -> ChunkOres {
    let (x0, z0) = (cx * 16, cz * 16);
    let mut rules = vec![0u8; ((top - crate::MIN_Y).max(0) * 256) as usize];
    for k in 0..RULE_COUNT {
        if rule(k).since > generation {
            continue;
        }
        let reach = reach(rule(k).size);
        for ocz in cz - 1..=cz + 1 {
            for ocx in cx - 1..=cx + 1 {
                for (mut rng, x, z) in attempt_columns(seed, k, ocx, ocz) {
                    // Nowhere near this chunk, or above everything in it.
                    if x + reach < x0 || x - reach > x0 + 15 || z + reach < z0 || z - reach > z0 + 15 {
                        continue;
                    }
                    let y = start_y(rule(k), &mut rng);
                    if y - reach >= top || y + reach <= crate::MIN_Y {
                        continue;
                    }
                    blob(
                        &mut rng,
                        x,
                        y,
                        z,
                        rule(k).size,
                        |bx, by, bz| {
                            if (x0..x0 + 16).contains(&bx)
                                && (z0..z0 + 16).contains(&bz)
                                && by > crate::MIN_Y
                                && by < top
                            {
                                rules[((by - crate::MIN_Y) * 256 + (bz - z0) * 16 + (bx - x0)) as usize] = k + 1;
                            }
                        },
                        (x0, x0 + 15, z0, z0 + 15, top),
                    );
                }
            }
        }
    }
    if generation >= 1 {
        veins(cx, cz, seed, top, &mut rules);
    }
    ChunkOres { top, rules }
}

/// Vanilla's large ore veins in chunk (cx, cz), over its rules' entries: where two fields both
/// near zero cross (a winding tube a few blocks across), copper in granite between Y 0 and 50
/// where a slow third field is high, iron in tuff between −60 and −8 where it is low; thinner
/// toward either end of its heights. A third of a vein's blocks are ore, one in fifty raw ore.
fn veins(cx: i32, cz: i32, seed: u32, top: i32, rules: &mut [u8]) {
    use crate::caves::noise3;
    let (x0, z0) = (cx * 16, cz * 16);
    let (lo, hi) = (-60, 50.min(top - 1));
    if hi <= lo {
        return;
    }
    // The fields every 4 blocks, filled in between (so between a cell's corners each lies within
    // their least and greatest): the slow one everywhere, the two the tube follows only at the
    // corners of cells the slow one may put a vein in. Cells no vein can reach are passed over.
    let ny = ((hi - lo) / 4 + 2) as usize;
    let point = |i: usize, j: usize, k: usize| {
        ((x0 + i as i32 * 4) as f64, (lo + k as i32 * 4) as f64, (z0 + j as i32 * 4) as f64)
    };
    let index = |i: usize, j: usize, k: usize| (k * 5 + j) * 5 + i;
    let mut lattice = vec![[0.0f64; 3]; 5 * 5 * ny];
    let mut tubes = vec![false; 5 * 5 * ny];
    for k in 0..ny {
        for j in 0..5 {
            for i in 0..5 {
                let (x, y, z) = point(i, j, k);
                lattice[index(i, j, k)][0] = noise3(x / 150.0, y / 150.0, z / 150.0, seed ^ 0x7E1);
            }
        }
    }
    for k in 0..ny - 1 {
        let (ya, yb) = (lo + k as i32 * 4, (lo + k as i32 * 4 + 4).min(hi));
        if ya >= hi {
            break;
        }
        for j in 0..4 {
            for i in 0..4 {
                let corners = [
                    index(i, j, k),
                    index(i + 1, j, k),
                    index(i, j + 1, k),
                    index(i + 1, j + 1, k),
                    index(i, j, k + 1),
                    index(i + 1, j, k + 1),
                    index(i, j + 1, k + 1),
                    index(i + 1, j + 1, k + 1),
                ];
                let (least, most) = corners
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(a, b), &c| (a.min(lattice[c][0]), b.max(lattice[c][0])));
                let copper = most > 0.3 && ya <= 50 && yb > 0;
                let iron = least < -0.3 && ya <= -8 && yb > -60;
                if !copper && !iron {
                    continue;
                }
                for (n, &c) in corners.iter().enumerate() {
                    if !tubes[c] {
                        let (x, y, z) = point(i + n % 2, j + n / 2 % 2, k + n / 4);
                        lattice[c][1] = noise3(x / 24.0, y / 24.0, z / 24.0, seed ^ 0x7E2);
                        lattice[c][2] = noise3(x / 24.0, y / 24.0, z / 24.0, seed ^ 0x7E3);
                        tubes[c] = true;
                    }
                }
                // A tube runs where both fields are near zero: none here if either is as far as
                // a tube is wide (0.07 at most) on the same side at every corner.
                let beyond = |q: usize| {
                    corners.iter().all(|&c| lattice[c][q] >= 0.07) || corners.iter().all(|&c| lattice[c][q] <= -0.07)
                };
                if beyond(1) || beyond(2) {
                    continue;
                }
                vein_cell(&lattice, (i, j, k), ya..yb, (cx, cz), lo, seed, rules);
            }
        }
    }
}

/// The blocks of one cell of [`veins`]' lattice (`i`, `j`, `k`; `ys` its heights).
fn vein_cell(
    lattice: &[[f64; 3]],
    (i, j, k): (usize, usize, usize),
    ys: std::ops::Range<i32>,
    (cx, cz): (i32, i32),
    lo: i32,
    seed: u32,
    rules: &mut [u8],
) {
    let (x0, z0) = (cx * 16, cz * 16);
    let at = |i: usize, j: usize, k: usize| lattice[(k * 5 + j) * 5 + i];
    for y in ys {
        let ty = ((y - lo) % 4) as f64 / 4.0;
        for lz in j as i32 * 4..j as i32 * 4 + 4 {
            let tz = (lz % 4) as f64 / 4.0;
            for lx in i as i32 * 4..i as i32 * 4 + 4 {
                let tx = (lx % 4) as f64 / 4.0;
                let mut f = [0.0; 3];
                for (q, v) in f.iter_mut().enumerate() {
                    let c = |di: usize, dj: usize, dk: usize| at(i + di, j + dj, k + dk)[q];
                    let a = c(0, 0, 0) + (c(1, 0, 0) - c(0, 0, 0)) * tx;
                    let b = c(0, 1, 0) + (c(1, 1, 0) - c(0, 1, 0)) * tx;
                    let d = c(0, 0, 1) + (c(1, 0, 1) - c(0, 0, 1)) * tx;
                    let e = c(0, 1, 1) + (c(1, 1, 1) - c(0, 1, 1)) * tx;
                    let near = a + (b - a) * tz;
                    let far = d + (e - d) * tz;
                    *v = near + (far - near) * ty;
                }
                let (copper, (ylo, yhi)) = if f[0] > 0.3 {
                    (true, (0, 50))
                } else if f[0] < -0.3 {
                    (false, (-60, -8))
                } else {
                    continue;
                };
                if y < ylo || y > yhi {
                    continue;
                }
                // Thinner toward the ends of its heights.
                let edge = (((y - ylo).min(yhi - y)) as f64 / 20.0).clamp(0.0, 1.0);
                let w = 0.07 * (0.4 + 0.6 * edge);
                if f[1].abs().max(f[2].abs()) >= w {
                    continue;
                }
                let (wx, wz) = (x0 + lx, z0 + lz);
                let r = terrain_core::noise::hash01(wx, wz, (y as u32).wrapping_mul(0x9E37_79B9) ^ seed ^ 0x7E4);
                let part = if r < 0.02 {
                    2
                } else if r < 0.35 {
                    1
                } else {
                    0
                };
                rules[((y - crate::MIN_Y) * 256 + lz * 16 + lx) as usize] =
                    VEIN_FIRST + if copper { 0 } else { 3 } + part;
            }
        }
    }
}

/// A blob's blocks: spheres of varying size along a short line through (x, y, z) at a random
/// heading, the shape vanilla's ore blobs have. Only those in `clip` (x from and to, z from and
/// to, and below a top) are visited; the random stream runs the same either way.
fn blob(
    rng: &mut Rng,
    x: i32,
    y: i32,
    z: i32,
    size: u32,
    mut put: impl FnMut(i32, i32, i32),
    clip: (i32, i32, i32, i32, i32),
) {
    let (clip_x0, clip_x1, clip_z0, clip_z1, top) = clip;
    let heading = rng.f64() * PI;
    let half = size as f64 / 8.0;
    let (sx, sz) = (heading.sin() * half, heading.cos() * half);
    let (xa, xb) = (x as f64 + 0.5 + sx, x as f64 + 0.5 - sx);
    let (za, zb) = (z as f64 + 0.5 + sz, z as f64 + 0.5 - sz);
    let (ya, yb) = ((y + rng.below(3) - 1) as f64, (y + rng.below(3) - 1) as f64);
    // No sphere is wider than this, whatever its random size.
    let most = size as f64 / 16.0 + 1.5;
    let sines = sines(size);
    for i in 0..size {
        let t = i as f64 / size as f64;
        let (px, py, pz) = (xa + (xb - xa) * t, ya + (yb - ya) * t, za + (zb - za) * t);
        if px + most < clip_x0 as f64
            || px - most >= (clip_x1 + 1) as f64
            || pz + most < clip_z0 as f64
            || pz - most >= (clip_z1 + 1) as f64
            || py - most >= top as f64
            || py + most < (crate::MIN_Y + 1) as f64
        {
            // Out of the clip: its size drawn all the same, so the stream runs on as before.
            rng.f64();
            continue;
        }
        let r = ((sines[i as usize] + 1.0) * rng.f64() * size as f64 / 16.0 + 1.0) / 2.0;
        let (bx0, bx1) = (((px - r).floor() as i32).max(clip_x0), ((px + r).floor() as i32).min(clip_x1));
        let (bz0, bz1) = (((pz - r).floor() as i32).max(clip_z0), ((pz + r).floor() as i32).min(clip_z1));
        let (by0, by1) = (((py - r).floor() as i32).max(crate::MIN_Y + 1), ((py + r).floor() as i32).min(top - 1));
        for by in by0..=by1 {
            let dy = (by as f64 + 0.5 - py) / r;
            for bx in bx0..=bx1 {
                let dx = (bx as f64 + 0.5 - px) / r;
                let dxy = dx * dx + dy * dy;
                if dxy >= 1.0 {
                    continue;
                }
                for bz in bz0..=bz1 {
                    let dz = (bz as f64 + 0.5 - pz) / r;
                    if dxy + dz * dz < 1.0 {
                        put(bx, by, bz);
                    }
                }
            }
        }
    }
}

/// sin(π i / `size`) for each of a blob's spheres `i`, worked out once a size.
fn sines(size: u32) -> &'static [f64] {
    static SINES: std::sync::OnceLock<Vec<Vec<f64>>> = std::sync::OnceLock::new();
    let all = SINES.get_or_init(|| {
        let largest = RULES.iter().map(|r| r.size).max().unwrap_or(0);
        (0..=largest).map(|size| (0..size).map(|i| (PI * (i as f64 / size as f64)).sin()).collect()).collect()
    });
    &all[size as usize]
}

/// Rock vanilla's blobs replace (`base_stone_overworld`), and whether it is the deep kind.
fn host(s: State) -> Option<bool> {
    if [Stone, Granite, Diorite, Andesite].iter().any(|b| s == (*b).into()) {
        Some(false)
    } else if s == Deepslate.into() || s == Tuff.into() {
        Some(true)
    } else {
        None
    }
}

fn under(u: Under, biome: &str, ground: terrain_core::Material) -> bool {
    use terrain_core::Material as M;
    match u {
        Under::Any => true,
        Under::Volcanic => matches!(ground, M::Basalt | M::Andesite | M::Tuff),
        Under::Granite => ground == M::Granite,
        Under::Limestone => matches!(ground, M::Limestone | M::Dolomite | M::Chalk | M::Downs),
        Under::Lowland => matches!(ground, M::Grass | M::Moor | M::Marsh | M::Mud),
        Under::Mountains => match biome {
            "minecraft:frozen_peaks"
            | "minecraft:snowy_slopes"
            | "minecraft:stony_peaks"
            | "minecraft:windswept_hills"
            | "minecraft:windswept_gravelly_hills" => true,
            // Cold bare rock, in the biome of the ground round it (`RockBiome::Ground`). In worlds
            // before generation 3 none of it has these: it is all `stony_peaks`.
            "minecraft:taiga" | "minecraft:old_growth_spruce_taiga" | "minecraft:snowy_plains" => {
                matches!(ground, M::Stone | M::Andesite | M::Tuff)
            }
            _ => false,
        },
        Under::Badlands => biome == "minecraft:badlands",
    }
}

/// What block (wx, wy, wz), now `here`, under `biome` and a column whose ground is `ground`,
/// becomes by rule `n` (a [`ChunkOres`] entry, number + 1, or a vein's), or None to leave it.
/// `exposed` says whether it touches air (asked only of rules that care).
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply(
    n: u8,
    here: State,
    biome: &str,
    ground: terrain_core::Material,
    exposed: impl FnOnce() -> bool,
    wx: i32,
    wy: i32,
    wz: i32,
) -> Option<State> {
    if n >= VEIN_FIRST {
        let deep = host(here)?;
        let (stone, deepslate) = VEIN_BLOCKS[(n - VEIN_FIRST) as usize];
        return Some(if deep { deepslate } else { stone }.into());
    }
    let r = rule(n.checked_sub(1)?);
    let deep = host(here)?;
    if !under(r.under, biome, ground) {
        return None;
    }
    if r.exposed_discard > 0.0 && exposed() {
        let u = terrain_core::noise::hash01(wx, wz, (wy as u32).wrapping_mul(0x2545_F491) ^ n as u32);
        if u < r.exposed_discard {
            return None;
        }
    }
    Some(
        match r.places {
            Places::Ore(stone, deepslate) => {
                if deep {
                    deepslate
                } else {
                    stone
                }
            }
            Places::Rock(b) => b,
        }
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::*;

    /// A blob crossing chunks is the same blob on every side: each chunk's share, worked out
    /// on its own, is what the whole blobs put there (the last rule's where they overlap).
    #[test]
    fn blobs_cross_chunks_whole() {
        let (seed, top) = (1907, 300);
        let mut whole: HashMap<(i32, i32, i32), u8> = HashMap::new();
        let everywhere = (i32::MIN / 2, i32::MAX / 2, i32::MIN / 2, i32::MAX / 2, top);
        for k in 0..RULE_COUNT {
            if rule(k).since > 0 {
                continue;
            }
            for ocz in -2..=2 {
                for ocx in -2..=2 {
                    for (mut rng, x, y, z) in attempts(seed, k, ocx, ocz) {
                        let reach = reach(rule(k).size);
                        let mut put = |bx: i32, by: i32, bz: i32| {
                            assert!(
                                (bx - x).abs() <= reach && (bz - z).abs() <= reach,
                                "a blob reaches further than reach()"
                            );
                            whole.insert((bx, by, bz), k + 1);
                        };
                        blob(&mut rng, x, y, z, rule(k).size, &mut put, everywhere);
                    }
                }
            }
        }
        for cz in -1..=1 {
            for cx in -1..=1 {
                let ores = chunk_ores(cx, cz, seed, top, 0);
                for y in crate::MIN_Y + 1..top {
                    for lz in 0..16 {
                        for lx in 0..16 {
                            let expected = whole.get(&(cx * 16 + lx, y, cz * 16 + lz)).copied().unwrap_or(0);
                            assert_eq!(ores.at(lx, y, lz), expected, "chunk {cx}, {cz} at {lx}, {y}, {lz}");
                        }
                    }
                }
            }
        }
    }

    /// Cold bare rock has emeralds under it whichever biome it has: its own (worlds before
    /// generation 3), or that of the snow or the ground round it. Forest floor has none.
    #[test]
    fn emeralds_lie_under_cold_bare_rock_in_every_generation() {
        use crate::blocks::{biome_for, RockBiome};
        use terrain_core::Material as M;
        for generation in 0..=crate::NEWEST_GENERATION {
            for above_snowline in [false, true] {
                let rock = RockBiome::of(generation, above_snowline);
                for temp in [-8.0, -3.0, 0.0, 4.0] {
                    for precip in [200.0, 800.0, 1600.0] {
                        for ground in [M::Stone, M::Andesite, M::Tuff] {
                            let biome = biome_for(temp, precip, ground, None, false, rock);
                            assert!(under(Under::Mountains, biome, ground), "{ground:?} in {biome}");
                        }
                    }
                }
            }
        }
        assert!(!under(Under::Mountains, "minecraft:taiga", M::Grass));
    }

    /// Every block lies within reach of its rule's heights; emeralds only under mountains,
    /// badlands gold only under badlands; deepslate kinds only in deepslate; nothing in sand.
    #[test]
    fn ores_where_vanilla_puts_them() {
        let mut blocks: BTreeMap<&str, usize> = BTreeMap::new();
        let n = 64;
        for c in 0..n {
            let ores = chunk_ores(c % 8, c / 8, 7, 320, 0);
            for y in crate::MIN_Y + 1..320 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let k = ores.at(lx, y, lz);
                        if k == 0 {
                            continue;
                        }
                        let r = rule(k - 1);
                        let (lo, hi) = match r.height {
                            Uniform(lo, hi) | Triangle(lo, hi) => (lo, hi),
                        };
                        assert!(
                            (lo - reach(r.size)..=hi + reach(r.size)).contains(&y),
                            "a block at Y {y} for heights {lo} to {hi}"
                        );
                        let host: State = if y < 0 { Deepslate.into() } else { Stone.into() };
                        if let Some(b) =
                            apply(k, host, "minecraft:stony_peaks", terrain_core::Material::Stone, || false, lx, y, lz)
                        {
                            let name = crate::blocks::STATES[b.index()].0;
                            assert_eq!(
                                name.starts_with("minecraft:deepslate_"),
                                y < 0 && name.ends_with("_ore"),
                                "{name} at Y {y}"
                            );
                            *blocks.entry(name).or_default() += 1;
                        }
                        let plains =
                            apply(k, host, "minecraft:plains", terrain_core::Material::Stone, || false, lx, y, lz)
                                .map(|b| crate::blocks::STATES[b.index()].0);
                        assert!(
                            !matches!(plains, Some("minecraft:emerald_ore" | "minecraft:deepslate_emerald_ore")),
                            "an emerald under plains"
                        );
                        assert_eq!(
                            apply(
                                k,
                                Block::Sand.into(),
                                "minecraft:plains",
                                terrain_core::Material::Stone,
                                || false,
                                lx,
                                y,
                                lz
                            ),
                            None,
                            "ore in sand"
                        );
                    }
                }
            }
        }
        // For the record: blocks a chunk in solid stone up to Y 320 (vanilla's rules, so vanilla's amounts).
        eprintln!("{:?}", blocks.iter().map(|(k, v)| (k.to_string(), *v as f64 / n as f64)).collect::<Vec<_>>());
        assert!(blocks.contains_key("minecraft:emerald_ore") && blocks.contains_key("minecraft:deepslate_diamond_ore"));
    }

    /// Worlds from 0.26: large veins, copper in granite high, iron in tuff low, with raw blocks;
    /// and ores by the ground: copper under basalt, lapis under limestone.
    #[test]
    fn new_worlds_have_veins_and_ores_by_rock() {
        use terrain_core::Material as M;
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for c in 0..64 {
            let (cx, cz) = ((c % 8) * 9, (c / 8) * 11);
            let ores = chunk_ores(cx, cz, 7, 200, 1);
            for y in crate::MIN_Y + 1..200 {
                for i in 0..256 {
                    let k = ores.at(i % 16, y, i / 16);
                    if k == 0 {
                        continue;
                    }
                    let host: State = if y < 0 { Deepslate.into() } else { Stone.into() };
                    for (ground, tag) in [(M::Basalt, "basalt"), (M::Limestone, "limestone"), (M::Grass, "grass")] {
                        if let Some(b) = apply(k, host, "minecraft:plains", ground, || false, i, y, i) {
                            let name = crate::blocks::STATES[b.index()].0;
                            if k >= VEIN_FIRST {
                                if tag == "grass" {
                                    *counts.entry(name).or_default() += 1;
                                }
                            } else if rule(k - 1).since > 0 {
                                *counts
                                    .entry(if tag == "basalt" {
                                        "by rock under basalt"
                                    } else if tag == "limestone" {
                                        "by rock under limestone"
                                    } else {
                                        "by rock under grass"
                                    })
                                    .or_default() += 1;
                            }
                        }
                    }
                }
            }
        }
        eprintln!("{counts:?}");
        for b in [
            "minecraft:raw_copper_block",
            "minecraft:raw_iron_block",
            "minecraft:copper_ore",
            "minecraft:deepslate_iron_ore",
            "minecraft:granite",
            "minecraft:tuff",
        ] {
            assert!(counts.get(b).copied().unwrap_or(0) > 0, "no {b} in veins");
        }
        assert!(
            counts.get("by rock under basalt").copied().unwrap_or(0) > 0
                && counts.get("by rock under limestone").copied().unwrap_or(0) > 0
        );
        // None in older worlds.
        let old = chunk_ores(0, 0, 7, 200, 0);
        assert!((crate::MIN_Y + 1..200).all(|y| (0..256).all(|i| old.at(i % 16, y, i / 16) < VEIN_FIRST)));
    }
}
