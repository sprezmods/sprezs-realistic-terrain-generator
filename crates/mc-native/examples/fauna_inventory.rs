//! Which vanilla biomes each built-in continent's columns get (so which vanilla mobs spawn on
//! it), from one placement of each in a world: its square sampled every few blocks.
//! usage: fauna_inventory [seed] [stride]
use std::collections::BTreeMap;

use mc_export::blocks::{biome_for, material, RockBiome};
use terrain_core::{generate_area_strided, Continent, World, WorldRules, MATERIAL_NAMES};
use terrain_native::{builtin_recipes, world_seed, NEWEST_GENERATION};

fn main() {
    let seed: i64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1907);
    let stride: i32 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(16);
    let recipes = builtin_recipes();
    let names: Vec<String> = recipes.iter().map(|r| r.name.clone()).collect();
    let weights: Vec<f32> = recipes.iter().map(|r| r.weight).collect();
    let world =
        World::new(world_seed(seed), WorldRules::default(), recipes.into_iter().map(|r| r.recipe).collect(), &weights);
    // The first placement of each recipe, out to 200 km.
    let mut first: BTreeMap<usize, terrain_core::Placed> = BTreeMap::new();
    for p in world.within(-200_000.0, -200_000.0, 200_000.0, 200_000.0, 20_000) {
        first.entry(p.recipe).or_insert(p);
    }
    for (k, p) in &first {
        let s = world.settings(p);
        let c = Continent::build(&s);
        let size = c.size() as i32;
        let n = (size / stride) as usize;
        let a = generate_area_strided(&c, &s, 0, 0, n, n, stride);
        let sea = s.world.sea_level;
        let mut biomes: BTreeMap<&str, usize> = BTreeMap::new();
        let mut mats: BTreeMap<&str, usize> = BTreeMap::new();
        let (mut land, mut all) = (0usize, 0usize);
        let (mut tmin, mut tmax) = (f32::MAX, f32::MIN);
        for i in 0..n * n {
            let temp = a.climate[2 * i] as f32 - 64.0;
            let precip = a.climate[2 * i + 1] as f32 * 16.0;
            let water = a.water[i];
            let wet = water.is_finite() && water > a.top[i];
            // Skip the open sea around the continent (only its shelf counts).
            if wet && water == sea && water - a.top[i] > 12.0 {
                continue;
            }
            all += 1;
            let mat = material(a.mat[i]);
            let rock = RockBiome::of(NEWEST_GENERATION, a.above_snowline[i]);
            let b = biome_for(temp, precip, mat, wet.then(|| (water - a.top[i], water == sea)), false, rock);
            *biomes.entry(b.trim_start_matches("minecraft:")).or_default() += 1;
            if !wet {
                land += 1;
                tmin = tmin.min(temp);
                tmax = tmax.max(temp);
                *mats.entry(MATERIAL_NAMES.get(a.mat[i] as usize).copied().unwrap_or("?")).or_default() += 1;
            }
        }
        let share = |m: &BTreeMap<&str, usize>, total: usize| {
            let mut v: Vec<(&&str, &usize)> = m.iter().collect();
            v.sort_by(|a, b| b.1.cmp(a.1));
            v.iter()
                .filter(|(_, n)| **n * 100 >= total)
                .map(|(b, n)| format!("{b} {}%", **n * 100 / total.max(1)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        println!(
            "## {} ({size} blocks, {}% land, {tmin:.0} to {tmax:.0} °C on land)",
            names[*k],
            land * 100 / all.max(1)
        );
        println!("biomes: {}", share(&biomes, all));
        println!("ground: {}", share(&mats, land));
    }
}
