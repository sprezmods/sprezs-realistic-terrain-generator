//! Vanilla block states and biomes for terrain-core materials and climates, and SRTG's
//! layer and tree blocks.

use std::sync::OnceLock;

use terrain_core::flora::{builtin_plants, PlantForm, LEAVES, NEEDLE_SPRAYS, TONED, WOODS};
use terrain_core::Material;

/// Every block state the exporter places. The discriminant indexes `STATES`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// `minecraft:air`: an empty block, above the ground and where caves carve it out.
    Air,
    /// `minecraft:bedrock`: the world's lowest layer, thinning out over the four above it.
    Bedrock,
    /// `minecraft:stone`: bare stone ground, the rock under most soils, beds of grey limestone, and
    /// the basement rock under every column above Y 0.
    Stone,
    /// `minecraft:deepslate`: the basement rock below Y 0, mixed with stone at first and all
    /// deepslate from Y −8 down.
    Deepslate,
    /// `minecraft:dirt`: the soil under grass, moors, coarse dirt and chalk downs' turf, the top
    /// block under a grass layer, and pockets in the rock.
    Dirt,
    /// `minecraft:grass_block`: the top block of grass and of chalk downs' turf, where no layer
    /// block lies on it.
    GrassBlock,
    /// `minecraft:sand`: sand ground and its soil, the soil under a salt pan's crust, and the
    /// ground under a cactus standing in for a saguaro.
    Sand,
    /// `minecraft:sandstone`: the rock under sand and salt pans, the soil under a coral reef, and
    /// pale sandstone's top block and most of its beds.
    Sandstone,
    /// `minecraft:red_sand`: red sand ground and its soil.
    RedSand,
    /// `minecraft:red_sandstone`: the rock under red sand, a canyon's caprock, and one of the
    /// colours of a canyon's beds.
    RedSandstone,
    /// `minecraft:gravel`: gravel ground and its soil, and pockets in the rock.
    Gravel,
    /// `minecraft:basalt` (upright): the rock under basalt ground's top block, and the upper half
    /// of a lava tube's lining.
    Basalt,
    /// `minecraft:smooth_basalt`: basalt ground's top block, and the lower half of a lava tube's
    /// lining.
    SmoothBasalt,
    /// `minecraft:mud`: mud ground and its soil, and the soil under a marsh's moss.
    Mud,
    /// `minecraft:podzol`: a moor's top block.
    Podzol,
    /// `minecraft:moss_block`: a marsh's top block, and moss over lush caves' floors.
    MossBlock,
    /// `minecraft:coarse_dirt`: coarse dirt ground's top block.
    CoarseDirt,
    /// `minecraft:andesite`: andesite ground and its soil, beds of grey limestone, and pockets in
    /// the rock.
    Andesite,
    /// `minecraft:tuff`: tuff ground and its soil, dark streaks in grey limestone, pockets deep in
    /// the rock, and the rock round a large iron vein's ore.
    Tuff,
    /// `minecraft:terracotta`: one of the colours of a canyon's beds (and what stands for them all
    /// in [`layers_for`]), and a thin bed in pale sandstone.
    Terracotta,
    /// `minecraft:orange_terracotta`: the commonest colour of a canyon's beds.
    OrangeTerracotta,
    /// `minecraft:red_terracotta`: one of the colours of a canyon's beds.
    RedTerracotta,
    /// `minecraft:brown_terracotta`: one of the colours of a canyon's beds.
    BrownTerracotta,
    /// `minecraft:yellow_terracotta`: one of the colours of a canyon's beds, and a thin bed in pale
    /// sandstone.
    YellowTerracotta,
    /// `minecraft:white_terracotta`: one of the colours of a canyon's beds, and thin beds in
    /// dolomite and pale sandstone.
    WhiteTerracotta,
    /// `minecraft:light_gray_terracotta`: one of the colours of a canyon's beds, and a thin bed in
    /// dolomite.
    LightGrayTerracotta,
    /// `minecraft:calcite`: chalk, the rock under chalk downs' soil, a salt pan's crust, and
    /// dolomite's top block and many of its beds.
    Calcite,
    /// `minecraft:granite`: granite outcrops and their soil, pockets in the rock, and the rock
    /// round a large copper vein's ore.
    Granite,
    /// `minecraft:diorite`: beds of dolomite, and pockets in the rock.
    Diorite,
    /// `minecraft:smooth_sandstone`: beds of pale sandstone, and a thin bed in dolomite.
    SmoothSandstone,
    /// `minecraft:packed_ice`: a glacier's top block, and the packed snow under snow ground's top
    /// block.
    PackedIce,
    /// `minecraft:blue_ice`: a glacier's ice under its top block.
    BlueIce,
    /// `minecraft:tube_coral_block`: a reef's top block in its blue patches (see [`coral_block`]).
    TubeCoralBlock,
    /// `minecraft:brain_coral_block`: a reef's top block in its pink patches (see [`coral_block`]),
    /// and what stands for all five colours in [`layers_for`].
    BrainCoralBlock,
    /// `minecraft:bubble_coral_block`: a reef's top block in its purple patches (see
    /// [`coral_block`]).
    BubbleCoralBlock,
    /// `minecraft:fire_coral_block`: a reef's top block in its red patches (see [`coral_block`]).
    FireCoralBlock,
    /// `minecraft:horn_coral_block`: a reef's top block in its yellow patches (see
    /// [`coral_block`]).
    HornCoralBlock,
    /// `minecraft:snow_block`: snow ground's top whole block (snow layers may lie on it).
    SnowBlock,
    /// `minecraft:water`: a block of the sea, a lake or a river, of a cave the sea floods, or of a
    /// still stream on a karst cave's floor.
    Water,
    /// `minecraft:ice`: the top block of water that is frozen over (where it is colder than −3 °C).
    Ice,
    /// `minecraft:snow` 1 layer (1/8 block) deep: the partial block on a snow column, as are the
    /// seven after it (see [`snow_layers`]).
    Snow1,
    /// `minecraft:snow` 2 layers (2/8 block) deep.
    Snow2,
    /// `minecraft:snow` 3 layers (3/8 block) deep.
    Snow3,
    /// `minecraft:snow` 4 layers (4/8 block) deep.
    Snow4,
    /// `minecraft:snow` 5 layers (5/8 block) deep.
    Snow5,
    /// `minecraft:snow` 6 layers (6/8 block) deep.
    Snow6,
    /// `minecraft:snow` 7 layers (7/8 block) deep.
    Snow7,
    /// `minecraft:snow` 8 layers deep, a whole block: on a snow column whose top is at a
    /// whole-block height.
    Snow8,
    /// `minecraft:coal_ore`: coal ore in stone (or granite, diorite, andesite).
    CoalOre,
    /// `minecraft:deepslate_coal_ore`: coal ore in deepslate or tuff.
    DeepslateCoalOre,
    /// `minecraft:iron_ore`: iron ore in stone (or granite, diorite, andesite).
    IronOre,
    /// `minecraft:deepslate_iron_ore`: iron ore in deepslate or tuff.
    DeepslateIronOre,
    /// `minecraft:copper_ore`: copper ore in stone (or granite, diorite, andesite).
    CopperOre,
    /// `minecraft:deepslate_copper_ore`: copper ore in deepslate or tuff.
    DeepslateCopperOre,
    /// `minecraft:gold_ore`: gold ore in stone (or granite, diorite, andesite).
    GoldOre,
    /// `minecraft:deepslate_gold_ore`: gold ore in deepslate or tuff.
    DeepslateGoldOre,
    /// `minecraft:redstone_ore`: redstone ore in stone (or granite, diorite, andesite).
    RedstoneOre,
    /// `minecraft:deepslate_redstone_ore`: redstone ore in deepslate or tuff.
    DeepslateRedstoneOre,
    /// `minecraft:diamond_ore`: diamond ore in stone (or granite, diorite, andesite).
    DiamondOre,
    /// `minecraft:deepslate_diamond_ore`: diamond ore in deepslate or tuff.
    DeepslateDiamondOre,
    /// `minecraft:lapis_ore`: lapis lazuli ore in stone (or granite, diorite, andesite).
    LapisOre,
    /// `minecraft:deepslate_lapis_ore`: lapis lazuli ore in deepslate or tuff.
    DeepslateLapisOre,
    /// `minecraft:emerald_ore`: emerald ore in stone (or granite, diorite, andesite), under
    /// mountain biomes only.
    EmeraldOre,
    /// `minecraft:deepslate_emerald_ore`: emerald ore in deepslate or tuff, under mountain biomes
    /// only.
    DeepslateEmeraldOre,
    /// `minecraft:lava`: fills what caves carve from Y −55 down.
    Lava,
    // Caves (see `caves.rs`).
    /// `minecraft:dripstone_block`: patches of karst caves' floors and roofs, where their
    /// stalagmites stand and their stalactites hang.
    DripstoneBlock,
    /// `minecraft:moss_carpet`: on lush caves' moss; in worlds of vanilla blocks also on fallen
    /// logs and standing in for the mod's mosses.
    MossCarpet,
    /// `minecraft:glow_lichen` on the block above it: on a cave's roof.
    GlowLichenUp,
    /// `minecraft:pointed_dripstone` hanging, its tip: a stalactite's lowest block.
    PointedDripstoneDownTip,
    /// `minecraft:pointed_dripstone` hanging, its frustum: the block above a stalactite's tip.
    PointedDripstoneDownFrustum,
    /// `minecraft:pointed_dripstone` hanging, a middle piece: between the base and the frustum of
    /// a stalactite four or more blocks long.
    PointedDripstoneDownMiddle,
    /// `minecraft:pointed_dripstone` hanging, its base: the top block of a stalactite three or more
    /// blocks long.
    PointedDripstoneDownBase,
    /// `minecraft:pointed_dripstone` standing, its tip: a stalagmite's top block.
    PointedDripstoneUpTip,
    /// `minecraft:pointed_dripstone` standing, its frustum: the block under a stalagmite's tip.
    PointedDripstoneUpFrustum,
    /// `minecraft:pointed_dripstone` standing, a middle piece: between the base and the frustum of
    /// a stalagmite four or more blocks long.
    PointedDripstoneUpMiddle,
    /// `minecraft:pointed_dripstone` standing, its base: the lowest block of a stalagmite three or
    /// more blocks long.
    PointedDripstoneUpBase,
    /// `minecraft:cave_vines` without glow berries: the lowest block of a vine hanging from a lush
    /// cave's roof, full grown (age 25) so that it grows no further down.
    CaveVines,
    /// `minecraft:cave_vines` with glow berries: a hanging vine's lowest block in fruit, full grown
    /// likewise.
    CaveVinesBerries,
    /// `minecraft:cave_vines_plant` without glow berries: a block of a hanging vine above its
    /// lowest.
    CaveVinesPlant,
    /// `minecraft:cave_vines_plant` with glow berries: a block of a hanging vine above its lowest,
    /// in fruit.
    CaveVinesPlantBerries,
    // Ripe cocoa pods hung on a trunk, facing it: north, east, south, west.
    /// `minecraft:cocoa`, ripe (age 2), facing north: a pod on the south side of a cacao's trunk.
    CocoaNorth,
    /// `minecraft:cocoa`, ripe (age 2), facing east: a pod on the west side of a cacao's trunk.
    CocoaEast,
    /// `minecraft:cocoa`, ripe (age 2), facing south: a pod on the north side of a cacao's trunk.
    CocoaSouth,
    /// `minecraft:cocoa`, ripe (age 2), facing west: a pod on the east side of a cacao's trunk.
    CocoaWest,
    // Caves of worlds from mod 0.26 (see `caves.rs`): glow lichen on walls (the wall north,
    // east, south, west of it), springs (a source in the rock, set flowing once the chunk is in
    // the world), the deep dark's sculk.
    /// `minecraft:glow_lichen` on the block north of it: on a cave's wall.
    GlowLichenNorth,
    /// `minecraft:glow_lichen` on the block east of it: on a cave's wall.
    GlowLichenEast,
    /// `minecraft:glow_lichen` on the block south of it: on a cave's wall.
    GlowLichenSouth,
    /// `minecraft:glow_lichen` on the block west of it: on a cave's wall.
    GlowLichenWest,
    /// `minecraft:water` written with `level=0`: a spring in a cave's wall, or a karst stream's
    /// water; a source the game sets flowing once its chunk is in the world.
    WaterSpring,
    /// `minecraft:lava` written with `level=0`: a spring of lava in a deep cave's wall, set flowing
    /// as a spring of water is.
    LavaSpring,
    /// `minecraft:sculk`: the floors of caves in the deep dark.
    Sculk,
    /// `minecraft:sculk_vein` on the block under it: here and there on the deep dark's sculk.
    SculkVeinDown,
    /// `minecraft:sculk_sensor`: now and then on the deep dark's sculk.
    SculkSensor,
    /// `minecraft:sculk_shrieker` that can summon the warden: rarely, on the deep dark's sculk.
    SculkShrieker,
    /// `minecraft:spore_blossom`: now and then under a lush cave's roof.
    SporeBlossom,
    /// `minecraft:azalea`: now and then on a lush cave's moss.
    Azalea,
    /// `minecraft:flowering_azalea`: now and then on a lush cave's moss, less often than a plain
    /// one.
    FloweringAzalea,
    // Ore veins' raw blocks, and clay on lake and river beds (worlds from 0.26).
    /// `minecraft:raw_iron_block`: now and then in a large iron vein.
    RawIronBlock,
    /// `minecraft:raw_copper_block`: now and then in a large copper vein.
    RawCopperBlock,
    /// `minecraft:clay`: patches of the beds of shallow lakes and rivers.
    Clay,
}

/// How many [`Block`]s there are: they take the first of [`State`]'s indices.
pub const BLOCK_COUNT: usize = Block::Clay as usize + 1;

/// (name, properties) per block, in `Block` order. Unlisted properties take their defaults.
pub const STATES: [(&str, &[(&str, &str)]); BLOCK_COUNT] = [
    ("minecraft:air", &[]),
    ("minecraft:bedrock", &[]),
    ("minecraft:stone", &[]),
    ("minecraft:deepslate", &[]),
    ("minecraft:dirt", &[]),
    ("minecraft:grass_block", &[]),
    ("minecraft:sand", &[]),
    ("minecraft:sandstone", &[]),
    ("minecraft:red_sand", &[]),
    ("minecraft:red_sandstone", &[]),
    ("minecraft:gravel", &[]),
    ("minecraft:basalt", &[]),
    ("minecraft:smooth_basalt", &[]),
    ("minecraft:mud", &[]),
    ("minecraft:podzol", &[]),
    ("minecraft:moss_block", &[]),
    ("minecraft:coarse_dirt", &[]),
    ("minecraft:andesite", &[]),
    ("minecraft:tuff", &[]),
    ("minecraft:terracotta", &[]),
    ("minecraft:orange_terracotta", &[]),
    ("minecraft:red_terracotta", &[]),
    ("minecraft:brown_terracotta", &[]),
    ("minecraft:yellow_terracotta", &[]),
    ("minecraft:white_terracotta", &[]),
    ("minecraft:light_gray_terracotta", &[]),
    ("minecraft:calcite", &[]),
    ("minecraft:granite", &[]),
    ("minecraft:diorite", &[]),
    ("minecraft:smooth_sandstone", &[]),
    ("minecraft:packed_ice", &[]),
    ("minecraft:blue_ice", &[]),
    ("minecraft:tube_coral_block", &[]),
    ("minecraft:brain_coral_block", &[]),
    ("minecraft:bubble_coral_block", &[]),
    ("minecraft:fire_coral_block", &[]),
    ("minecraft:horn_coral_block", &[]),
    ("minecraft:snow_block", &[]),
    ("minecraft:water", &[]),
    ("minecraft:ice", &[]),
    ("minecraft:snow", &[("layers", "1")]),
    ("minecraft:snow", &[("layers", "2")]),
    ("minecraft:snow", &[("layers", "3")]),
    ("minecraft:snow", &[("layers", "4")]),
    ("minecraft:snow", &[("layers", "5")]),
    ("minecraft:snow", &[("layers", "6")]),
    ("minecraft:snow", &[("layers", "7")]),
    ("minecraft:snow", &[("layers", "8")]),
    ("minecraft:coal_ore", &[]),
    ("minecraft:deepslate_coal_ore", &[]),
    ("minecraft:iron_ore", &[]),
    ("minecraft:deepslate_iron_ore", &[]),
    ("minecraft:copper_ore", &[]),
    ("minecraft:deepslate_copper_ore", &[]),
    ("minecraft:gold_ore", &[]),
    ("minecraft:deepslate_gold_ore", &[]),
    ("minecraft:redstone_ore", &[]),
    ("minecraft:deepslate_redstone_ore", &[]),
    ("minecraft:diamond_ore", &[]),
    ("minecraft:deepslate_diamond_ore", &[]),
    ("minecraft:lapis_ore", &[]),
    ("minecraft:deepslate_lapis_ore", &[]),
    ("minecraft:emerald_ore", &[]),
    ("minecraft:deepslate_emerald_ore", &[]),
    ("minecraft:lava", &[]),
    ("minecraft:dripstone_block", &[]),
    ("minecraft:moss_carpet", &[]),
    (
        "minecraft:glow_lichen",
        &[
            ("down", "false"),
            ("east", "false"),
            ("north", "false"),
            ("south", "false"),
            ("up", "true"),
            ("waterlogged", "false"),
            ("west", "false"),
        ],
    ),
    ("minecraft:pointed_dripstone", &[("thickness", "tip"), ("vertical_direction", "down"), ("waterlogged", "false")]),
    (
        "minecraft:pointed_dripstone",
        &[("thickness", "frustum"), ("vertical_direction", "down"), ("waterlogged", "false")],
    ),
    (
        "minecraft:pointed_dripstone",
        &[("thickness", "middle"), ("vertical_direction", "down"), ("waterlogged", "false")],
    ),
    ("minecraft:pointed_dripstone", &[("thickness", "base"), ("vertical_direction", "down"), ("waterlogged", "false")]),
    ("minecraft:pointed_dripstone", &[("thickness", "tip"), ("vertical_direction", "up"), ("waterlogged", "false")]),
    (
        "minecraft:pointed_dripstone",
        &[("thickness", "frustum"), ("vertical_direction", "up"), ("waterlogged", "false")],
    ),
    ("minecraft:pointed_dripstone", &[("thickness", "middle"), ("vertical_direction", "up"), ("waterlogged", "false")]),
    ("minecraft:pointed_dripstone", &[("thickness", "base"), ("vertical_direction", "up"), ("waterlogged", "false")]),
    // Grown out (age 25), so they don't grow on down to the floor.
    ("minecraft:cave_vines", &[("age", "25"), ("berries", "false")]),
    ("minecraft:cave_vines", &[("age", "25"), ("berries", "true")]),
    ("minecraft:cave_vines_plant", &[("berries", "false")]),
    ("minecraft:cave_vines_plant", &[("berries", "true")]),
    ("minecraft:cocoa", &[("age", "2"), ("facing", "north")]),
    ("minecraft:cocoa", &[("age", "2"), ("facing", "east")]),
    ("minecraft:cocoa", &[("age", "2"), ("facing", "south")]),
    ("minecraft:cocoa", &[("age", "2"), ("facing", "west")]),
    (
        "minecraft:glow_lichen",
        &[
            ("down", "false"),
            ("east", "false"),
            ("north", "true"),
            ("south", "false"),
            ("up", "false"),
            ("waterlogged", "false"),
            ("west", "false"),
        ],
    ),
    (
        "minecraft:glow_lichen",
        &[
            ("down", "false"),
            ("east", "true"),
            ("north", "false"),
            ("south", "false"),
            ("up", "false"),
            ("waterlogged", "false"),
            ("west", "false"),
        ],
    ),
    (
        "minecraft:glow_lichen",
        &[
            ("down", "false"),
            ("east", "false"),
            ("north", "false"),
            ("south", "true"),
            ("up", "false"),
            ("waterlogged", "false"),
            ("west", "false"),
        ],
    ),
    (
        "minecraft:glow_lichen",
        &[
            ("down", "false"),
            ("east", "false"),
            ("north", "false"),
            ("south", "false"),
            ("up", "false"),
            ("waterlogged", "false"),
            ("west", "true"),
        ],
    ),
    // A source written with its level said, so the game's side can tell a spring from still
    // water (`"[level=0]"`) and set it flowing.
    ("minecraft:water", &[("level", "0")]),
    ("minecraft:lava", &[("level", "0")]),
    ("minecraft:sculk", &[]),
    (
        "minecraft:sculk_vein",
        &[
            ("down", "true"),
            ("east", "false"),
            ("north", "false"),
            ("south", "false"),
            ("up", "false"),
            ("waterlogged", "false"),
            ("west", "false"),
        ],
    ),
    ("minecraft:sculk_sensor", &[]),
    ("minecraft:sculk_shrieker", &[("can_summon", "true")]),
    ("minecraft:spore_blossom", &[]),
    ("minecraft:azalea", &[]),
    ("minecraft:flowering_azalea", &[]),
    ("minecraft:raw_iron_block", &[]),
    ("minecraft:raw_copper_block", &[]),
    ("minecraft:clay", &[]),
];

/// The banded rock of material `m` at height `y`: the canyon's coloured sandstone beds (see
/// `terrain_core::BANDS`), or pale dolomite's or grey limestone's.
pub fn band_block(m: Material, y: i32) -> Block {
    use Block::*;
    match m {
        // Calcite and diorite, with thin cream, pale pink and grey beds.
        Material::Dolomite => [
            Calcite,
            Calcite,
            Diorite,
            Calcite,
            SmoothSandstone,
            Diorite,
            Diorite,
            Calcite,
            WhiteTerracotta,
            Calcite,
            Diorite,
            LightGrayTerracotta,
        ][y.rem_euclid(12) as usize],
        // Sandstone and smooth sandstone, with thin pale, buff and brown beds.
        Material::Sandstone => [
            Sandstone,
            Sandstone,
            SmoothSandstone,
            Sandstone,
            WhiteTerracotta,
            Sandstone,
            Sandstone,
            SmoothSandstone,
            Sandstone,
            Terracotta,
            Sandstone,
            SmoothSandstone,
            Sandstone,
            YellowTerracotta,
        ][y.rem_euclid(14) as usize],
        // Stone and andesite, with dark tuff streaks.
        Material::Limestone => {
            [Stone, Stone, Andesite, Stone, Tuff, Stone, Andesite, Andesite, Stone, Stone, Tuff, Andesite]
                [y.rem_euclid(12) as usize]
        }
        // Same order as terrain_core::BAND_NAMES.
        _ => [
            RedSandstone,
            OrangeTerracotta,
            RedTerracotta,
            Terracotta,
            BrownTerracotta,
            YellowTerracotta,
            WhiteTerracotta,
            LightGrayTerracotta,
        ][terrain_core::band(y) as usize],
    }
}

/// A reef's coral block for a column, in patches of each colour.
pub fn coral_block(x: i32, z: i32) -> Block {
    use Block::*;
    let h = terrain_core::noise::hash01(x.div_euclid(3), z.div_euclid(3), 0xC0BA);
    [TubeCoralBlock, BrainCoralBlock, BubbleCoralBlock, FireCoralBlock, HornCoralBlock][((h * 5.0) as usize).min(4)]
}

/// Vanilla snow layers 1–8 (8 is a whole block of snow layers, the top of a column).
pub fn snow_layers(n: u8) -> Block {
    [Block::Snow1, Block::Snow2, Block::Snow3, Block::Snow4, Block::Snow5, Block::Snow6, Block::Snow7, Block::Snow8]
        [(n.clamp(1, 8) - 1) as usize]
}

/// SRTG's layer blocks (see `mod/` at the repository root): 1–8 layers of
/// 1/8 block each, for surfaces between whole blocks. Same names as the mod's `ModBlocks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// `terraintool:grass_layer`: on grass and chalk downs.
    Grass,
    /// `terraintool:dirt_layer`: what a grass layer dies back to in the game; no material's own.
    Dirt,
    /// `terraintool:coarse_dirt_layer`: on coarse dirt.
    CoarseDirt,
    /// `terraintool:podzol_layer`: on moors.
    Podzol,
    /// `terraintool:mud_layer`: on mud.
    Mud,
    /// `terraintool:moss_layer`: on marshes.
    Moss,
    /// `terraintool:sand_layer`: on sand.
    Sand,
    /// `terraintool:red_sand_layer`: on red sand.
    RedSand,
    /// `terraintool:gravel_layer`: on gravel.
    Gravel,
    /// `terraintool:stone_layer`: on bare stone.
    Stone,
    /// `terraintool:andesite_layer`: on andesite.
    Andesite,
    /// `terraintool:tuff_layer`: on tuff.
    Tuff,
    /// `terraintool:smooth_basalt_layer`: on basalt.
    SmoothBasalt,
}

/// How many kinds of layer block there are.
pub const LAYER_COUNT: usize = Layer::SmoothBasalt as usize + 1;

/// Each layer block's registry name, in [`Layer`] order.
pub const LAYER_NAMES: [&str; LAYER_COUNT] = [
    "terraintool:grass_layer",
    "terraintool:dirt_layer",
    "terraintool:coarse_dirt_layer",
    "terraintool:podzol_layer",
    "terraintool:mud_layer",
    "terraintool:moss_layer",
    "terraintool:sand_layer",
    "terraintool:red_sand_layer",
    "terraintool:gravel_layer",
    "terraintool:stone_layer",
    "terraintool:andesite_layer",
    "terraintool:tuff_layer",
    "terraintool:smooth_basalt_layer",
];

const LAYER_PROPS: [&[(&str, &str)]; 8] = [
    &[("layers", "1")],
    &[("layers", "2")],
    &[("layers", "3")],
    &[("layers", "4")],
    &[("layers", "5")],
    &[("layers", "6")],
    &[("layers", "7")],
    &[("layers", "8")],
];

/// The layer block matching a material's surface block, if the mod has one. Snow uses
/// vanilla snow layers instead.
pub fn layer_for(m: Material) -> Option<Layer> {
    Some(match m {
        Material::Grass => Layer::Grass,
        Material::Stone => Layer::Stone,
        Material::Snow
        | Material::Strata
        | Material::Caprock
        | Material::Chalk
        | Material::Granite
        | Material::Dolomite
        | Material::Limestone
        | Material::Salt
        | Material::Ice
        | Material::Coral
        | Material::Sandstone => return None,
        Material::Downs => Layer::Grass,
        Material::Sand => Layer::Sand,
        Material::RedSand => Layer::RedSand,
        Material::Gravel => Layer::Gravel,
        Material::Basalt => Layer::SmoothBasalt,
        Material::Mud => Layer::Mud,
        Material::Moor => Layer::Podzol,
        Material::Marsh => Layer::Moss,
        Material::CoarseDirt => Layer::CoarseDirt,
        Material::Andesite => Layer::Andesite,
        Material::Tuff => Layer::Tuff,
    })
}

/// A block state as written into a chunk: a vanilla `Block`, a mod layer block with 1–8
/// layers (8 tops a column at a whole-block height), part of a tree (an
/// upright vanilla log, the mod's foliage by leaf-decay distance, tone and facing, or one of
/// its branches by thickness and connections), or a ground plant
/// (`terrain_core::flora::builtin_plants`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State(u32);

const LAYER_BASE: usize = BLOCK_COUNT;
const LOG_BASE: usize = LAYER_BASE + LAYER_COUNT * 8;
const FOLIAGE_BASE: usize = LOG_BASE + WOODS.len();
/// Foliage: leaf-decay distances (1–7) × tones (4) × facings (5; only conifer sprays have one).
const FOLIAGE_STATES: usize = 7 * 4 * 5;
const BRANCH_BASE: usize = FOLIAGE_BASE + LEAVES.len() * FOLIAGE_STATES;
/// Branch thicknesses (half-widths 1–7 px) × face connection sets × diagonal reaches.
const BRANCH_STATES: usize = 7 * 64 * DIAGONAL_NAMES.len();
/// Saguaro blocks: face connection sets × trunk or arm (`thin`).
const SAGUARO_BASE: usize = BRANCH_BASE + WOODS.len() * BRANCH_STATES;
/// Fallen logs: along x or z × thicknesses (half-widths 2–8 px) × mossy or not.
const FALLEN_BASE: usize = SAGUARO_BASE + 64 * 2;
const FALLEN_STATES: usize = 2 * 7 * 2;
/// Wall moss: the faces it covers.
const WALL_MOSS_BASE: usize = FALLEN_BASE + WOODS.len() * FALLEN_STATES;
/// Branches standing in water, waterlogged: of the one wood that does (mangrove roots).
const WET_BRANCH_BASE: usize = WALL_MOSS_BASE + 64;
const PLANT_BASE: usize = WET_BRANCH_BASE + BRANCH_STATES;
/// The wood whose branches can stand in water.
pub const WET_WOOD: &str = "mangrove";

const DIGITS: [&str; 9] = ["0", "1", "2", "3", "4", "5", "6", "7", "8"];
const FACINGS: [&str; 5] = ["north", "east", "south", "west", "up"];
const BOOLS: [&str; 2] = ["false", "true"];
/// The mod's `Diagonal` values: none, the twelve half arms (in `terrain_core::flora::DIAGONALS`
/// order), then the six rods.
const DIAGONAL_NAMES: [&str; 19] = [
    "none", "nu", "nd", "su", "sd", "eu", "ed", "wu", "wd", "ne", "nw", "se", "sw", "nu_sd", "nd_su", "eu_wd", "ed_wu",
    "ne_sw", "nw_se",
];
/// The rods' halves (bits of `DIAGONALS`), in `DIAGONAL_NAMES` order from 13.
const RODS: [(u32, u32); 6] = [(0, 3), (1, 2), (4, 7), (5, 6), (8, 11), (9, 10)];

/// The `diagonal` value for a set of diagonal links: none, one half, or a rod.
fn diagonal_index(mask: u16) -> usize {
    match mask.count_ones() {
        0 => 0,
        1 => 1 + mask.trailing_zeros() as usize,
        _ => RODS.iter().position(|&(a, b)| mask == (1 << a) | (1 << b)).map_or(0, |k| 13 + k),
    }
}

/// States per plant: two halves of a tall one (waterlogged or not, if it can be), 4 amounts ×
/// 4 facings of a segmented one, a column's block and the one on its top.
fn plant_states(form: PlantForm) -> usize {
    match form {
        PlantForm::Double | PlantForm::Column | PlantForm::SubmergedTall | PlantForm::Kelp => 2,
        PlantForm::Emergent => 4,
        PlantForm::Segments => 16,
        PlantForm::Single | PlantForm::Floating | PlantForm::Submerged => 1,
    }
}

/// Each built-in plant's first state, and the number of states in all.
fn plant_layout() -> &'static (Vec<usize>, usize) {
    static LAYOUT: OnceLock<(Vec<usize>, usize)> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        let mut at = PLANT_BASE;
        let mut first = Vec::new();
        for p in builtin_plants() {
            first.push(at);
            at += plant_states(p.form);
        }
        (first, at)
    })
}

/// How many states there are: dense indices run below this (the structure library's palette,
/// then the vanilla stand-ins of worlds of vanilla blocks, last).
pub fn state_count() -> usize {
    extras_base() + extras().len()
}

/// Where the vanilla stand-ins begin: after everything else, so no other state's index moved
/// when they came (worlds of the mod's blocks generate the same indices as before).
fn extras_base() -> usize {
    plant_layout().1 + crate::structures::library().palette.len()
}

/// The vanilla woods standing in for the barks of `WOODS`, by index.
pub const VANILLA_WOOD_OF: [usize; 10] = [0, 1, 2, 3, 4, 9, 5, 6, 7, 8];
/// The fences standing in for thin branches of each of `VANILLA_WOODS`: of the wood whose planks
/// are nearest its bark's colour (an acacia's grey twigs as spruce fences, not orange ones; a
/// birch's white ones pale oak's, a poplar's dark oak's).
pub const VANILLA_FENCE_OF: [usize; 10] = [1, 3, 6, 3, 1, 3, 6, 1, 1, 3];
/// Vanilla woods whose logs, wood and fences worlds of vanilla blocks use (poplar is 26.3's).
pub const VANILLA_WOODS: [&str; 10] =
    ["oak", "spruce", "birch", "dark_oak", "acacia", "cherry", "pale_oak", "mangrove", "jungle", "poplar"];
/// Vanilla leaves worlds of vanilla blocks use (the poplars' autumn colours are 26.3's).
pub const VANILLA_LEAVES: [&str; 13] = [
    "oak",
    "spruce",
    "birch",
    "jungle",
    "acacia",
    "dark_oak",
    "mangrove",
    "cherry",
    "azalea",
    "pale_oak",
    "orange_poplar",
    "red_poplar",
    "yellow_poplar",
];

/// The vanilla leaves standing in for foliage `leaf` (one of `LEAVES`): the same where vanilla
/// has them (26.3 has the poplars' orange, red and yellow), else the nearest in colour and kind.
pub fn vanilla_leaf(leaf: &str) -> usize {
    let v = match leaf {
        "oak" | "maple" | "beech" | "hawthorn" | "willow" => "oak",
        "spruce" | "pine" | "juniper" | "fir" | "larch" => "spruce",
        "birch" | "aspen" => "birch",
        "orange_poplar" => "orange_poplar",
        "red_poplar" => "red_poplar",
        "yellow_poplar" => "yellow_poplar",
        "jungle" | "palm" | "fan_palm" => "jungle",
        "acacia" => "acacia",
        "dark_oak" => "dark_oak",
        "mangrove" => "mangrove",
        "cherry" => "cherry",
        "azalea" => "azalea",
        "pale_oak" => "pale_oak",
        _ => "oak",
    };
    VANILLA_LEAVES.iter().position(|l| *l == v).unwrap_or(0)
}

// The vanilla stand-ins, in order: logs (wood × axis y, x, z), wood (bark all round), fences
// (wood × faces north, east, south, west × waterlogged), leaves (leaf × distance 1–7),
// mangrove roots (dry, waterlogged), leaf litter (amount 1–4 × facing), then single states.
const EX_LOG: usize = 0;
const EX_BARK: usize = EX_LOG + VANILLA_WOODS.len() * 3;
const EX_FENCE: usize = EX_BARK + VANILLA_WOODS.len();
const EX_LEAVES: usize = EX_FENCE + VANILLA_WOODS.len() * 32;
const EX_ROOTS: usize = EX_LEAVES + VANILLA_LEAVES.len() * 7;
const EX_LITTER: usize = EX_ROOTS + 2;
const EX_SINGLE: usize = EX_LITTER + 16;
/// Single vanilla stand-ins, by name.
pub const VANILLA_SINGLES: [(&str, &[(&str, &str)]); 15] = [
    ("minecraft:bush", &[]),
    ("minecraft:lily_of_the_valley", &[]),
    ("minecraft:azure_bluet", &[]),
    ("minecraft:lilac", &[("half", "lower")]),
    ("minecraft:lilac", &[("half", "upper")]),
    ("minecraft:pale_moss_carpet", &[("bottom", "true")]),
    ("minecraft:sugar_cane", &[]),
    ("minecraft:carrots", &[("age", "7")]),
    ("minecraft:potatoes", &[("age", "7")]),
    ("minecraft:beetroots", &[("age", "3")]),
    ("minecraft:wheat", &[("age", "7")]),
    ("minecraft:farmland", &[]),
    ("minecraft:pumpkin", &[]),
    ("minecraft:melon", &[]),
    ("minecraft:tall_grass", &[("half", "upper")]),
];

/// The vanilla stand-ins' names and properties, made once.
fn extras() -> &'static Vec<(String, Vec<(&'static str, &'static str)>)> {
    static EXTRAS: OnceLock<Vec<(String, Vec<(&'static str, &'static str)>)>> = OnceLock::new();
    EXTRAS.get_or_init(|| {
        let mut v = Vec::new();
        for w in VANILLA_WOODS {
            for axis in ["y", "x", "z"] {
                v.push((format!("minecraft:{w}_log"), vec![("axis", axis)]));
            }
        }
        for w in VANILLA_WOODS {
            v.push((format!("minecraft:{w}_wood"), vec![("axis", "y")]));
        }
        for w in VANILLA_WOODS {
            for k in 0..32usize {
                let face = |bit: usize| BOOLS[k >> bit & 1];
                v.push((
                    format!("minecraft:{w}_fence"),
                    vec![
                        ("north", face(0)),
                        ("east", face(1)),
                        ("south", face(2)),
                        ("west", face(3)),
                        ("waterlogged", face(4)),
                    ],
                ));
            }
        }
        for l in VANILLA_LEAVES {
            for d in 1..=7usize {
                v.push((
                    format!("minecraft:{l}_leaves"),
                    vec![("distance", DIGITS[d]), ("persistent", BOOLS[(d == 7) as usize])],
                ));
            }
        }
        for wet in BOOLS {
            v.push(("minecraft:mangrove_roots".to_string(), vec![("waterlogged", wet)]));
        }
        for k in 0..16usize {
            v.push((
                "minecraft:leaf_litter".to_string(),
                vec![("segment_amount", DIGITS[k / 4 + 1]), ("facing", FACINGS[k % 4])],
            ));
        }
        for (name, props) in VANILLA_SINGLES {
            v.push((name.to_string(), props.to_vec()));
        }
        v
    })
}

/// Block names built from the wood and leaf lists, made once.
struct Names {
    logs: Vec<String>,
    foliage: Vec<String>,
    branches: Vec<String>,
    fallen: Vec<String>,
}

fn names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| Names {
        logs: WOODS.iter().map(|w| format!("minecraft:{w}_log")).collect(),
        foliage: LEAVES.iter().map(|l| format!("terraintool:{l}_foliage")).collect(),
        branches: WOODS.iter().map(|w| format!("terraintool:{w}_branch")).collect(),
        fallen: WOODS.iter().map(|w| format!("terraintool:{w}_fallen_log")).collect(),
    })
}

impl State {
    /// Air ([`Block::Air`]): an empty block.
    pub const AIR: State = State(Block::Air as u32);

    /// The mod's layer block `kind` with `n` layers (1–8, each 1/8 block).
    pub fn layer(kind: Layer, n: u8) -> State {
        State((LAYER_BASE + kind as usize * 8 + (n.clamp(1, 8) - 1) as usize) as u32)
    }

    /// An upright log of `WOODS[wood]`.
    pub fn log(wood: usize) -> State {
        State((LOG_BASE + wood.min(WOODS.len() - 1)) as u32)
    }

    /// Foliage of `LEAVES[leaf]`, `distance` (1–7) steps from wood (at 7 the game would let it
    /// decay, so it is written persistent instead), its tree's `tone` (0–3) and, for conifer
    /// sprays, its `facing` (0–3 north, east, south, west; 4 up).
    pub fn foliage(leaf: usize, distance: u8, tone: u8, facing: u8) -> State {
        let k = ((distance.clamp(1, 7) - 1) as usize * 4 + (tone & 3) as usize) * 5 + facing.min(4) as usize;
        State((FOLIAGE_BASE + leaf.min(LEAVES.len() - 1) * FOLIAGE_STATES + k) as u32)
    }

    /// A branch of `WOODS[wood]`, `px` (2–14) pixels thick, connected through the faces in
    /// `conn` (bits: north, east, south, west, up, down) and across the edges in `diag` (bits of
    /// `terrain_core::flora::DIAGONALS`: none, one, or two opposite ones).
    pub fn branch(wood: usize, px: u8, conn: u8, diag: u16) -> State {
        let t = (px / 2).clamp(1, 7) as usize;
        let k = ((t - 1) * 64 + (conn & 63) as usize) * DIAGONAL_NAMES.len() + diagonal_index(diag);
        State((BRANCH_BASE + wood.min(WOODS.len() - 1) * BRANCH_STATES + k) as u32)
    }

    /// Built-in plant `plant`: the upper half of a tall one if `upper` (the lower one standing
    /// in water if `wet`, for plants that can), `amount` (1–4) pieces facing `facing` (north,
    /// east, south, west) of a segmented one.
    pub fn plant(plant: usize, upper: bool, wet: bool, amount: u8, facing: u8) -> State {
        let p = &builtin_plants()[plant];
        let part = match p.form {
            PlantForm::Double | PlantForm::Column | PlantForm::SubmergedTall | PlantForm::Kelp => upper as usize,
            PlantForm::Emergent => upper as usize * 2 + (wet && !upper) as usize,
            PlantForm::Segments => (amount.clamp(1, 4) - 1) as usize * 4 + (facing & 3) as usize,
            PlantForm::Single | PlantForm::Floating | PlantForm::Submerged => 0,
        };
        State((plant_layout().0[plant] + part) as u32)
    }

    /// A saguaro block: the faces it connects through (bits north, east, south, west, up,
    /// down) and whether it is an arm.
    pub fn saguaro(conn: u8, thin: bool) -> State {
        State((SAGUARO_BASE + thin as usize * 64 + (conn & 63) as usize) as u32)
    }

    /// A fallen log of `WOODS[wood]` lying along x (or z), `half` px (2–8) half its width,
    /// with moss along its top or not.
    pub fn fallen(wood: usize, along_z: bool, half: u8, mossy: bool) -> State {
        let k = (along_z as usize * 7 + (half.clamp(2, 8) - 2) as usize) * 2 + mossy as usize;
        State((FALLEN_BASE + wood.min(WOODS.len() - 1) * FALLEN_STATES + k) as u32)
    }

    /// Wall moss covering `faces` of its block (bits: north, east, south, west, up, down).
    pub fn wall_moss(faces: u8) -> State {
        State((WALL_MOSS_BASE + (faces & 63) as usize) as u32)
    }

    /// A branch of `WET_WOOD` standing in water: as [`State::branch`], waterlogged.
    pub fn branch_wet(px: u8, conn: u8, diag: u16) -> State {
        let t = (px / 2).clamp(1, 7) as usize;
        let k = ((t - 1) * 64 + (conn & 63) as usize) * DIAGONAL_NAMES.len() + diagonal_index(diag);
        State((WET_BRANCH_BASE + k) as u32)
    }

    /// A vanilla log of `VANILLA_WOODS[wood]` along `axis` (0 y, 1 x, 2 z).
    pub fn vanilla_log(wood: usize, axis: u8) -> State {
        State((extras_base() + EX_LOG + wood.min(VANILLA_WOODS.len() - 1) * 3 + axis.min(2) as usize) as u32)
    }

    /// `VANILLA_WOODS[wood]`'s wood: bark all round.
    pub fn vanilla_bark(wood: usize) -> State {
        State((extras_base() + EX_BARK + wood.min(VANILLA_WOODS.len() - 1)) as u32)
    }

    /// A fence of `VANILLA_WOODS[wood]` joined through `faces` (bits north, east, south, west), in water or not.
    pub fn vanilla_fence(wood: usize, faces: u8, wet: bool) -> State {
        State(
            (extras_base()
                + EX_FENCE
                + wood.min(VANILLA_WOODS.len() - 1) * 32
                + (faces & 15) as usize
                + 16 * wet as usize) as u32,
        )
    }

    /// `VANILLA_LEAVES[leaf]` leaves `distance` (1–7) from a log, persistent at 7.
    pub fn vanilla_leaves(leaf: usize, distance: u8) -> State {
        State(
            (extras_base() + EX_LEAVES + leaf.min(VANILLA_LEAVES.len() - 1) * 7 + (distance.clamp(1, 7) - 1) as usize)
                as u32,
        )
    }

    /// Mangrove roots, waterlogged or not.
    pub fn vanilla_roots(wet: bool) -> State {
        State((extras_base() + EX_ROOTS + wet as usize) as u32)
    }

    /// Vanilla leaf litter: `amount` (1–4) pieces facing `facing` (north, east, south, west).
    pub fn vanilla_litter(amount: u8, facing: u8) -> State {
        State((extras_base() + EX_LITTER + (amount.clamp(1, 4) - 1) as usize * 4 + (facing & 3) as usize) as u32)
    }

    /// One of `VANILLA_SINGLES`, by name and the first of its properties' values ("" for any).
    pub fn vanilla_single(name: &str, value: &str) -> State {
        let k = VANILLA_SINGLES
            .iter()
            .position(|(n, p)| *n == name && (value.is_empty() || p.first().is_some_and(|(_, v)| *v == value)))
            .unwrap_or_else(|| panic!("no vanilla stand-in {name} {value}"));
        State((extras_base() + EX_SINGLE + k) as u32)
    }

    /// Whether it is one of the vanilla stand-ins (worlds of vanilla blocks only).
    pub fn is_vanilla_extra(self) -> bool {
        self.0 as usize >= extras_base()
    }

    /// Entry `p` of the structure library's palette (see `crate::structures`).
    pub fn structure(p: usize) -> State {
        State((plant_layout().1 + p) as u32)
    }

    /// Whether it is one of the structure library's states.
    pub fn is_structure(self) -> bool {
        (plant_layout().1..extras_base()).contains(&(self.0 as usize))
    }

    /// Snow or mod layers: a layer block on top of a column (8 layers included).
    pub fn is_partial(self) -> bool {
        let i = self.0 as usize;
        (Block::Snow1 as usize..=Block::Snow8 as usize).contains(&i) || (LAYER_BASE..LOG_BASE).contains(&i)
    }

    /// The mod's foliage, or vanilla leaves standing in for it.
    pub fn is_foliage(self) -> bool {
        let i = self.0 as usize;
        (FOLIAGE_BASE..BRANCH_BASE).contains(&i) || (extras_base() + EX_LEAVES..extras_base() + EX_ROOTS).contains(&i)
    }

    /// This state as a far view needs it (Distant Horizons draws a block as a box of its
    /// colour): foliage one step from its wood and facing north, keeping its leaf and its tree's
    /// tone; a branch as a straight stem of its wood; the rest as they are. So a crown's blocks
    /// make a few runs, not one a block.
    pub fn far(self) -> State {
        let i = self.0 as usize;
        if (FOLIAGE_BASE..BRANCH_BASE).contains(&i) {
            let (leaf, k) = ((i - FOLIAGE_BASE) / FOLIAGE_STATES, (i - FOLIAGE_BASE) % FOLIAGE_STATES);
            return State((FOLIAGE_BASE + leaf * FOLIAGE_STATES + (k / 5 % 4) * 5) as u32);
        }
        if (BRANCH_BASE..SAGUARO_BASE).contains(&i) {
            return State::branch((i - BRANCH_BASE) / BRANCH_STATES, 8, 0b11_0000, 0);
        }
        let x = extras_base();
        if (x + EX_LEAVES..x + EX_ROOTS).contains(&i) {
            return State::vanilla_leaves((i - x - EX_LEAVES) / 7, 1);
        }
        self
    }

    /// Dense index below `state_count()`, for lookup tables.
    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// The state with dense index `i` (below [`state_count`]).
    pub fn from_index(i: usize) -> State {
        State(i as u32)
    }

    /// As the game's commands write it: `name[key=value,…]`.
    pub fn to_command_string(self) -> String {
        let (name, props) = self.name_props();
        if props.is_empty() {
            name.to_string()
        } else {
            let p: Vec<String> = props.iter().map(|(k, v)| format!("{k}={v}")).collect();
            format!("{name}[{}]", p.join(","))
        }
    }

    /// Registry name and the properties to write (unlisted ones take their defaults).
    pub fn name_props(self) -> (&'static str, Vec<(&'static str, &'static str)>) {
        let i = self.0 as usize;
        let structures = plant_layout().1;
        let ex = extras_base();
        if i >= ex {
            let (name, props) = &extras()[i - ex];
            return (name.as_str(), props.clone());
        }
        if i >= structures {
            return crate::structures::library().name_props(i - structures);
        }
        if i < LAYER_BASE {
            (STATES[i].0, STATES[i].1.to_vec())
        } else if i < LOG_BASE {
            let k = i - LAYER_BASE;
            (LAYER_NAMES[k / 8], LAYER_PROPS[k % 8].to_vec())
        } else if i < FOLIAGE_BASE {
            (names().logs[i - LOG_BASE].as_str(), vec![])
        } else if i < BRANCH_BASE {
            let (leaf, k) = ((i - FOLIAGE_BASE) / FOLIAGE_STATES, (i - FOLIAGE_BASE) % FOLIAGE_STATES);
            let (d, tone, facing) = (k / 20 + 1, k / 5 % 4, k % 5);
            let mut props = vec![("distance", DIGITS[d]), ("persistent", BOOLS[(d == 7) as usize])];
            if TONED.contains(&LEAVES[leaf]) {
                props.push(("tone", DIGITS[tone]));
            }
            if NEEDLE_SPRAYS.contains(&LEAVES[leaf]) {
                props.push(("facing", FACINGS[facing]));
            }
            (names().foliage[leaf].as_str(), props)
        } else if i >= WET_BRANCH_BASE && i < PLANT_BASE {
            let wood = WOODS.iter().position(|w| *w == WET_WOOD).unwrap_or(0);
            let mut props = branch_props(i - WET_BRANCH_BASE);
            props.push(("waterlogged", "true"));
            (names().branches[wood].as_str(), props)
        } else if i >= WALL_MOSS_BASE && i < PLANT_BASE {
            let faces = i - WALL_MOSS_BASE;
            let face = |bit: usize| BOOLS[faces >> bit & 1];
            (
                "terraintool:wall_moss",
                vec![
                    ("north", face(0)),
                    ("east", face(1)),
                    ("south", face(2)),
                    ("west", face(3)),
                    ("up", face(4)),
                    ("down", face(5)),
                ],
            )
        } else if i >= FALLEN_BASE && i < PLANT_BASE {
            let (wood, k) = ((i - FALLEN_BASE) / FALLEN_STATES, (i - FALLEN_BASE) % FALLEN_STATES);
            let props =
                vec![("axis", ["x", "z"][k / 14]), ("thickness", DIGITS[k / 2 % 7 + 2]), ("mossy", BOOLS[k % 2])];
            (names().fallen[wood].as_str(), props)
        } else if i >= SAGUARO_BASE && i < PLANT_BASE {
            let (thin, conn) = ((i - SAGUARO_BASE) / 64, (i - SAGUARO_BASE) % 64);
            let arm = |bit: usize| BOOLS[conn >> bit & 1];
            let props = vec![
                ("north", arm(0)),
                ("east", arm(1)),
                ("south", arm(2)),
                ("west", arm(3)),
                ("up", arm(4)),
                ("down", arm(5)),
                ("thin", BOOLS[thin]),
            ];
            ("terraintool:saguaro", props)
        } else if i < PLANT_BASE {
            let (wood, k) = ((i - BRANCH_BASE) / BRANCH_STATES, (i - BRANCH_BASE) % BRANCH_STATES);
            (names().branches[wood].as_str(), branch_props(k))
        } else {
            let (first, _) = plant_layout();
            let n = first.iter().rposition(|&f| f <= i).unwrap_or(0);
            let (p, part) = (&builtin_plants()[n], i - first[n]);
            if matches!(p.form, PlantForm::Column | PlantForm::Kelp) && part == 1 {
                return (p.top.as_str(), p.top_props.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect());
            }
            let mut props = match p.form {
                PlantForm::Double | PlantForm::SubmergedTall => vec![("half", ["lower", "upper"][part])],
                PlantForm::Column | PlantForm::Kelp => vec![],
                PlantForm::Emergent => vec![("half", ["lower", "upper"][part / 2]), ("waterlogged", BOOLS[part % 2])],
                PlantForm::Segments => {
                    vec![(p.amount_property.as_str(), DIGITS[part / 4 + 1]), ("facing", FACINGS[part % 4])]
                }
                PlantForm::Single | PlantForm::Floating | PlantForm::Submerged => vec![],
            };
            props.extend(p.props.iter().map(|(k, v)| (k.as_str(), v.as_str())));
            (p.block.as_str(), props)
        }
    }
}

/// Wild crops in worlds of vanilla blocks: ripe on a block of farmland (a crop stands nowhere else).
pub fn vanilla_crop(plant: usize) -> bool {
    matches!(builtin_plants()[plant].id.as_str(), "wild_carrot" | "wild_potato" | "sea_beet" | "wild_wheat")
}

/// Built-in plant `plant`'s part (as [`State::plant`] takes it) in a world of vanilla blocks:
/// itself if it is vanilla's, else the vanilla plant standing in for it (its `vanilla` in
/// `plants/plants.json`: kept under eye height, so tall meadow grass and ostrich fern are short
/// grass and fern), or nothing (the upper half of a tall plant whose stand-in is
/// one block; a plant in water whose stand-in can't be).
pub fn vanilla_plant(plant: usize, upper: bool, wet: bool, amount: u8, facing: u8) -> Option<State> {
    let p = &builtin_plants()[plant];
    if p.block.starts_with("minecraft:") {
        return Some(State::plant(plant, upper, wet, amount, facing));
    }
    let to = p.vanilla.as_str();
    if to.is_empty() {
        return None;
    }
    // In water (reeds, bulrushes and wild sugarcane standing in the shallows): seagrass round
    // their feet, nothing above.
    if wet && matches!(p.form, PlantForm::Emergent) {
        return if upper {
            None
        } else {
            builtin_plants().iter().position(|q| q.id == "seagrass").map(|s| State::plant(s, false, false, 1, 0))
        };
    }
    // A vanilla plant of the generator's own list: its own parts (tall if it is tall).
    if let Some(k) = builtin_plants().iter().position(|q| q.block == to) {
        let tall = matches!(builtin_plants()[k].form, PlantForm::Double);
        return if upper && !tall { None } else { Some(State::plant(k, upper && tall, false, amount, facing)) };
    }
    let name = to;
    match name {
        "minecraft:leaf_litter" => (!upper).then(|| State::vanilla_litter(amount, facing)),
        "minecraft:moss_carpet" => (!upper).then(|| Block::MossCarpet.into()),
        "minecraft:lilac" => Some(State::vanilla_single(name, if upper { "upper" } else { "lower" })),
        // Sugar cane two blocks tall, as the plant it stands in for.
        "minecraft:sugar_cane" => Some(State::vanilla_single(name, "")),
        _ => (!upper).then(|| State::vanilla_single(name, "")),
    }
}

impl From<Block> for State {
    fn from(b: Block) -> State {
        State(b as u32)
    }
}

/// A branch's properties from its index among a wood's branch states.
fn branch_props(k: usize) -> Vec<(&'static str, &'static str)> {
    let (k, diag) = (k / DIAGONAL_NAMES.len(), k % DIAGONAL_NAMES.len());
    let (t, conn) = (k / 64 + 1, k % 64);
    let arm = |bit: usize| BOOLS[conn >> bit & 1];
    vec![
        ("thickness", DIGITS[t]),
        ("north", arm(0)),
        ("east", arm(1)),
        ("south", arm(2)),
        ("west", arm(3)),
        ("up", arm(4)),
        ("down", arm(5)),
        ("diagonal", DIAGONAL_NAMES[diag]),
    ]
}

/// Surface block, the soil under it, and the rock beneath, for a material.
pub fn layers_for(m: Material) -> (Block, Block, Block) {
    use Block::*;
    match m {
        Material::Grass => (GrassBlock, Dirt, Stone),
        Material::Stone => (Stone, Stone, Stone),
        // Packed snow and ice under the surface: firn on a glacier, a block of it on a peak.
        Material::Snow => (SnowBlock, PackedIce, Stone),
        Material::Sand => (Sand, Sand, Sandstone),
        Material::RedSand => (RedSand, RedSand, RedSandstone),
        Material::Gravel => (Gravel, Gravel, Stone),
        Material::Basalt => (SmoothBasalt, Basalt, Basalt),
        Material::Mud => (Mud, Mud, Stone),
        Material::Moor => (Podzol, Dirt, Stone),
        Material::Marsh => (MossBlock, Mud, Stone),
        Material::CoarseDirt => (CoarseDirt, Dirt, Stone),
        Material::Andesite => (Andesite, Andesite, Stone),
        Material::Tuff => (Tuff, Tuff, Stone),
        // Banded below the surface (see `banded_from`); these stand in until then.
        Material::Strata => (Terracotta, Terracotta, Terracotta),
        Material::Caprock => (RedSandstone, RedSandstone, Terracotta),
        Material::Chalk => (Calcite, Calcite, Calcite),
        // Turf over chalk: a cut shows white rock a block down.
        Material::Downs => (GrassBlock, Dirt, Calcite),
        Material::Granite => (Granite, Granite, Stone),
        Material::Dolomite => (Calcite, Diorite, Diorite),
        Material::Limestone => (Stone, Andesite, Stone),
        Material::Salt => (Calcite, Sand, Sandstone),
        // Packed ice on top, blue ice through the glacier (its soil is the ice's thickness).
        Material::Ice => (PackedIce, BlueIce, Stone),
        // One colour stands in here; columns pick theirs (see `coral_block`).
        Material::Coral => (BrainCoralBlock, Sandstone, Stone),
        Material::Sandstone => (Sandstone, SmoothSandstone, Sandstone),
    }
}

/// How deep below the surface a column turns into the canyon's coloured beds, if it does:
/// at once for bare strata, under the cap for caprock.
pub fn banded_from(m: Material, soil: i32) -> Option<i32> {
    match m {
        Material::Strata => Some(0),
        Material::Caprock => Some(soil + 1),
        Material::Dolomite | Material::Limestone | Material::Sandstone => Some(1),
        _ => None,
    }
}

/// The material with id `id` (as an area's `mat` holds it); stone for an id no material has.
pub fn material(id: u8) -> Material {
    use Material::*;
    [
        Grass, Stone, Snow, Sand, RedSand, Gravel, Basalt, Mud, Moor, Marsh, CoarseDirt, Andesite, Tuff, Strata,
        Caprock, Chalk, Downs, Granite, Dolomite, Limestone, Salt, Ice, Coral, Sandstone,
    ]
    .get(id as usize)
    .copied()
    .unwrap_or(Stone)
}

/// Every vanilla biome [`biome_for`] gives a column, by index (the game's generator hands biomes
/// out by index).
pub const BIOMES: [&str; 34] = [
    "minecraft:badlands",
    "minecraft:cold_ocean",
    "minecraft:dark_forest",
    "minecraft:deep_cold_ocean",
    "minecraft:deep_frozen_ocean",
    "minecraft:deep_lukewarm_ocean",
    "minecraft:deep_ocean",
    "minecraft:desert",
    "minecraft:forest",
    "minecraft:frozen_ocean",
    "minecraft:frozen_peaks",
    "minecraft:frozen_river",
    "minecraft:jungle",
    "minecraft:lukewarm_ocean",
    "minecraft:mangrove_swamp",
    "minecraft:ocean",
    "minecraft:old_growth_spruce_taiga",
    "minecraft:plains",
    "minecraft:river",
    "minecraft:savanna",
    "minecraft:snowy_plains",
    "minecraft:snowy_slopes",
    "minecraft:sparse_jungle",
    "minecraft:stony_peaks",
    "minecraft:swamp",
    "minecraft:taiga",
    "minecraft:warm_ocean",
    "minecraft:windswept_gravelly_hills",
    "minecraft:windswept_hills",
    // Worlds from mod 0.26: beaches, and the caves' own biomes.
    "minecraft:beach",
    "minecraft:snowy_beach",
    "minecraft:lush_caves",
    "minecraft:dripstone_caves",
    "minecraft:deep_dark",
];

/// A biome's index in [`BIOMES`] (plains if it isn't there).
pub fn biome_index(name: &str) -> u8 {
    BIOMES.iter().position(|b| *b == name).or_else(|| BIOMES.iter().position(|b| *b == "minecraft:plains")).unwrap_or(0)
        as u8
}

/// Whose biome bare rock has. The biome decides the weather in game, so rock with one of its own
/// has rain and snow take turns wherever it lies among other ground.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RockBiome {
    /// Its own: `stony_peaks` where it is cold (worlds before generation 3).
    Own,
    /// That of the snow round it: above the snowline.
    Snow,
    /// That of the ground round it: below the snowline.
    Ground,
}

impl RockBiome {
    /// Whose biome bare rock has in a world of `generation`, above the snowline or below it.
    pub fn of(generation: u32, above_snowline: bool) -> Self {
        match (generation, above_snowline) {
            (0..=2, _) => RockBiome::Own,
            (_, true) => RockBiome::Snow,
            (_, false) => RockBiome::Ground,
        }
    }
}

/// Vanilla biome for a column, from its climate and surface. Vanilla biomes drive grass and
/// foliage colour, water colour, weather and mob spawning in game. `shore`: sand or gravel a
/// few blocks above the sea is a beach (worlds from mod 0.26: buried treasure lies on beaches).
/// `rock`: whose biome the column has if it is bare rock.
pub fn biome_for(
    temp_c: f32,
    precip_mm: f32,
    mat: Material,
    water: Option<(f32, bool)>,
    shore: bool,
    rock: RockBiome,
) -> &'static str {
    if let Some((depth, sea)) = water {
        if !sea {
            return if temp_c < 0.0 { "minecraft:frozen_river" } else { "minecraft:river" };
        }
        // Shallow warm water over mud: a mangrove swamp.
        if mat == Material::Mud && temp_c > 18.0 && depth <= 3.0 {
            return "minecraft:mangrove_swamp";
        }
        let deep = depth > 25.0;
        return match (temp_c, deep) {
            (t, false) if t < 0.0 => "minecraft:frozen_ocean",
            (t, true) if t < 0.0 => "minecraft:deep_frozen_ocean",
            (t, false) if t < 8.0 => "minecraft:cold_ocean",
            (t, true) if t < 8.0 => "minecraft:deep_cold_ocean",
            (t, false) if t < 20.0 => "minecraft:ocean",
            (t, true) if t < 20.0 => "minecraft:deep_ocean",
            (t, false) if t < 25.0 => "minecraft:lukewarm_ocean",
            (t, true) if t < 25.0 => "minecraft:deep_lukewarm_ocean",
            _ => "minecraft:warm_ocean",
        };
    }
    if shore && matches!(mat, Material::Sand | Material::Gravel) {
        return if temp_c < 0.0 { "minecraft:snowy_beach" } else { "minecraft:beach" };
    }
    let bare_rock = matches!(mat, Material::Stone | Material::Andesite | Material::Tuff | Material::Basalt);
    if mat == Material::Snow || (bare_rock && rock == RockBiome::Snow) {
        return if temp_c < -6.0 { "minecraft:frozen_peaks" } else { "minecraft:snowy_slopes" };
    }
    match mat {
        Material::Stone | Material::Andesite | Material::Tuff if temp_c < 6.0 && rock == RockBiome::Own => {
            return "minecraft:stony_peaks"
        }
        Material::Sand | Material::RedSand if precip_mm < 300.0 => {
            return if mat == Material::RedSand { "minecraft:badlands" } else { "minecraft:desert" };
        }
        Material::Strata | Material::Caprock => return "minecraft:badlands",
        Material::Salt => return "minecraft:desert",
        Material::Ice => return "minecraft:frozen_peaks",
        Material::Marsh | Material::Mud => {
            return if temp_c > 18.0 { "minecraft:mangrove_swamp" } else { "minecraft:swamp" }
        }
        Material::Moor => return "minecraft:windswept_hills",
        _ => {}
    }
    if temp_c < -2.0 {
        "minecraft:snowy_plains"
    } else if precip_mm < 300.0 {
        if temp_c > 13.0 {
            "minecraft:desert"
        } else {
            "minecraft:windswept_gravelly_hills"
        }
    } else if temp_c < 5.0 {
        if precip_mm > 1200.0 {
            "minecraft:old_growth_spruce_taiga"
        } else {
            "minecraft:taiga"
        }
    } else if temp_c > 22.0 && precip_mm > 1800.0 {
        "minecraft:jungle"
    } else if temp_c > 20.0 && precip_mm > 1100.0 {
        "minecraft:sparse_jungle"
    } else if temp_c > 18.0 {
        "minecraft:savanna"
    } else if precip_mm < 700.0 {
        "minecraft:plains"
    } else if precip_mm > 1500.0 {
        "minecraft:dark_forest"
    } else {
        "minecraft:forest"
    }
}

/// Bits per entry for a palette of `n` entries: enough for n - 1, at least `min_bits`.
pub fn bits_for(n: usize, min_bits: u32) -> u32 {
    let need = usize::BITS - (n.max(1) - 1).leading_zeros();
    need.max(min_bits)
}

/// Packs palette indices the way 1.16+ chunks store them: whole entries per long, low
/// bits first, no entry spanning two longs.
pub fn pack(indices: &[u16], bits: u32) -> Vec<i64> {
    let per = (64 / bits) as usize;
    let mut out = vec![0u64; indices.len().div_ceil(per)];
    for (i, &v) in indices.iter().enumerate() {
        out[i / per] |= (v as u64) << ((i % per) as u32 * bits);
    }
    out.into_iter().map(|v| v as i64).collect()
}

/// Inverse of `pack`, for tests.
pub fn unpack(data: &[i64], bits: u32, count: usize) -> Vec<u16> {
    let per = (64 / bits) as usize;
    let mask = (1u64 << bits) - 1;
    (0..count).map(|i| ((data[i / per] as u64 >> ((i % per) as u32 * bits)) & mask) as u16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_matches_vanilla_sizes() {
        // Sizes seen in a real 1.21.5 chunk: 7 entries → 4 bits → 256 longs; 23 → 5 bits → 342.
        assert_eq!(bits_for(7, 4), 4);
        assert_eq!(pack(&vec![0; 4096], bits_for(7, 4)).len(), 256);
        assert_eq!(bits_for(23, 4), 5);
        assert_eq!(pack(&vec![0; 4096], bits_for(23, 4)).len(), 342);
        // Biomes: 2 entries → 1 bit → one long for 64 cells.
        assert_eq!(bits_for(2, 0), 1);
        assert_eq!(pack(&vec![0; 64], 1).len(), 1);
        let v: Vec<u16> = (0..4096).map(|i| (i * 7 % 23) as u16).collect();
        assert_eq!(unpack(&pack(&v, 5), 5, 4096), v);
    }

    #[test]
    fn states_name_vanilla_and_layer_blocks() {
        assert_eq!(State::from(Block::GrassBlock).name_props(), ("minecraft:grass_block", vec![]));
        assert_eq!(State::layer(Layer::Grass, 3).name_props(), ("terraintool:grass_layer", vec![("layers", "3")]));
        assert_eq!(State::layer(Layer::SmoothBasalt, 7).name_props().0, "terraintool:smooth_basalt_layer");
        assert_eq!(State::layer(Layer::SmoothBasalt, 8).index(), LOG_BASE - 1);
        assert_eq!(State::layer(Layer::Sand, 8).name_props(), ("terraintool:sand_layer", vec![("layers", "8")]));
        assert_eq!(State::from(snow_layers(8)).name_props(), ("minecraft:snow", vec![("layers", "8")]));
        // Indices stay small enough for the per-section lookup table.
        assert!(state_count() < 200_000, "{} states", state_count());
    }

    #[test]
    fn states_name_tree_blocks() {
        assert_eq!(State::log(1).name_props(), ("minecraft:spruce_log", vec![]));
        let leaf = |id: &str| LEAVES.iter().position(|l| *l == id).unwrap();
        assert_eq!(
            State::foliage(leaf("oak"), 3, 2, 0).name_props(),
            ("terraintool:oak_foliage", vec![("distance", "3"), ("persistent", "false"), ("tone", "2")])
        );
        assert_eq!(
            State::foliage(leaf("spruce"), 9, 1, 4).name_props(),
            (
                "terraintool:spruce_foliage",
                vec![("distance", "7"), ("persistent", "true"), ("tone", "1"), ("facing", "up")]
            )
        );
        // Vanilla-textured leaves have neither.
        assert_eq!(
            State::foliage(leaf("cherry"), 2, 3, 1).name_props(),
            ("terraintool:cherry_foliage", vec![("distance", "2"), ("persistent", "false")])
        );
        let b = State::branch(2, 6, 0b010001, 0);
        assert_eq!(
            b.name_props(),
            (
                "terraintool:birch_branch",
                vec![
                    ("thickness", "3"),
                    ("north", "true"),
                    ("east", "false"),
                    ("south", "false"),
                    ("west", "false"),
                    ("up", "true"),
                    ("down", "false"),
                    ("diagonal", "none")
                ]
            )
        );
        // One diagonal half, and a rod (north-up with south-down).
        assert_eq!(State::branch(0, 4, 0, 1 << 4).name_props().1[7], ("diagonal", "eu"));
        assert_eq!(State::branch(0, 4, 0, (1 << 0) | (1 << 3)).name_props().1[7], ("diagonal", "nu_sd"));
        assert_eq!(State::branch(WOODS.len() - 1, 14, 63, (1 << 9) | (1 << 10)).index(), SAGUARO_BASE - 1);
        assert_eq!(
            State::saguaro(0b100010, true).name_props(),
            (
                "terraintool:saguaro",
                vec![
                    ("north", "false"),
                    ("east", "true"),
                    ("south", "false"),
                    ("west", "false"),
                    ("up", "false"),
                    ("down", "true"),
                    ("thin", "true")
                ]
            )
        );
        assert_eq!(State::saguaro(63, true).index(), FALLEN_BASE - 1);
        assert_eq!(
            State::fallen(1, true, 5, true).name_props(),
            ("terraintool:spruce_fallen_log", vec![("axis", "z"), ("thickness", "5"), ("mossy", "true")])
        );
        assert_eq!(
            State::fallen(0, false, 2, false).name_props(),
            ("terraintool:oak_fallen_log", vec![("axis", "x"), ("thickness", "2"), ("mossy", "false")])
        );
        assert_eq!(State::fallen(WOODS.len() - 1, true, 8, true).index(), WALL_MOSS_BASE - 1);
        assert_eq!(
            State::wall_moss(0b000101).name_props(),
            (
                "terraintool:wall_moss",
                vec![
                    ("north", "true"),
                    ("east", "false"),
                    ("south", "true"),
                    ("west", "false"),
                    ("up", "false"),
                    ("down", "false")
                ]
            )
        );
        assert_eq!(State::wall_moss(63).index(), WET_BRANCH_BASE - 1);
        let wet = State::branch_wet(4, 0b000001, 0).name_props();
        assert_eq!(wet.0, "terraintool:mangrove_branch");
        assert!(
            wet.1.contains(&("waterlogged", "true"))
                && wet.1.contains(&("thickness", "2"))
                && wet.1.contains(&("north", "true"))
        );
        assert_eq!(State::branch_wet(14, 63, 0b11 << 0).index() < PLANT_BASE, true);
        assert!(State::foliage(4, 2, 0, 0).is_foliage() && !b.is_foliage() && !State::log(0).is_foliage());
        assert!(
            State::from(Block::Snow3).is_partial()
                && State::layer(Layer::Grass, 2).is_partial()
                && !State::log(0).is_partial()
        );
    }

    #[test]
    fn states_name_plants() {
        let plants = builtin_plants();
        let at = |id: &str| plants.iter().position(|p| p.id == id).unwrap();
        assert_eq!(State::plant(at("fern"), false, false, 1, 0).name_props(), ("minecraft:fern", vec![]));
        assert_eq!(
            State::plant(at("tall_grass"), true, false, 1, 0).name_props(),
            ("minecraft:tall_grass", vec![("half", "upper")])
        );
        assert_eq!(
            State::plant(at("reeds"), false, true, 1, 0).name_props(),
            ("terraintool:reeds", vec![("half", "lower"), ("waterlogged", "true")])
        );
        assert_eq!(
            State::plant(at("leaf_litter"), false, false, 3, 2).name_props(),
            ("terraintool:leaf_litter", vec![("segment_amount", "3"), ("facing", "south")])
        );
        assert_eq!(
            State::plant(at("wildflowers"), false, false, 4, 3).name_props(),
            ("minecraft:wildflowers", vec![("flower_amount", "4"), ("facing", "west")])
        );
        assert_eq!(State::plant(at("heather"), false, false, 1, 0).name_props().0, "terraintool:heather");
        assert_eq!(State::plant(at("cactus"), false, false, 3, 0).name_props(), ("minecraft:cactus", vec![]));
        assert_eq!(State::plant(at("cactus"), true, false, 1, 0).name_props(), ("minecraft:cactus_flower", vec![]));
        // The plants' states end where the structure library's begin, and the vanilla stand-ins
        // come after those, running to the end.
        let last = plants.len() - 1;
        assert_eq!(State::plant(last, true, false, 4, 3).index() + 1, State::structure(0).index());
        let ends = State::structure(0).index() + crate::structures::library().palette.len();
        assert_eq!(State::vanilla_log(0, 0).index(), ends);
        assert!(State::vanilla_log(0, 0).is_vanilla_extra() && !State::structure(0).is_vanilla_extra());
        assert!(!State::vanilla_log(0, 0).is_structure());
        assert_eq!(State::vanilla_single("minecraft:tall_grass", "upper").index() + 1, state_count());
    }

    #[test]
    fn vanilla_stand_ins_are_vanilla_and_name_what_they_stand_for() {
        assert_eq!(State::vanilla_log(1, 1).name_props(), ("minecraft:spruce_log", vec![("axis", "x")]));
        assert_eq!(State::vanilla_bark(4).name_props(), ("minecraft:acacia_wood", vec![("axis", "y")]));
        assert_eq!(
            State::vanilla_fence(3, 0b0101, true).name_props(),
            (
                "minecraft:dark_oak_fence",
                vec![
                    ("north", "true"),
                    ("east", "false"),
                    ("south", "true"),
                    ("west", "false"),
                    ("waterlogged", "true")
                ]
            )
        );
        assert_eq!(
            State::vanilla_leaves(VANILLA_LEAVES.iter().position(|l| *l == "birch").unwrap(), 3).name_props(),
            ("minecraft:birch_leaves", vec![("distance", "3"), ("persistent", "false")])
        );
        assert_eq!(State::vanilla_leaves(0, 9).name_props().1, vec![("distance", "7"), ("persistent", "true")]);
        assert!(State::vanilla_leaves(2, 4).is_foliage() && !State::vanilla_log(0, 0).is_foliage());
        assert_eq!(State::vanilla_leaves(2, 4).far(), State::vanilla_leaves(2, 1));
        assert_eq!(
            State::vanilla_litter(3, 2).name_props(),
            ("minecraft:leaf_litter", vec![("segment_amount", "3"), ("facing", "south")])
        );
        assert_eq!(
            State::vanilla_roots(true).name_props(),
            ("minecraft:mangrove_roots", vec![("waterlogged", "true")])
        );
        // Every stand-in is vanilla's, and every one of the mod's plants has a vanilla one (or none).
        for i in State::vanilla_log(0, 0).index()..state_count() {
            assert!(
                State::from_index(i).name_props().0.starts_with("minecraft:"),
                "{}",
                State::from_index(i).to_command_string()
            );
        }
        let plants = builtin_plants();
        for (k, p) in plants.iter().enumerate() {
            for upper in [false, true] {
                for wet in [false, true] {
                    if let Some(s) = vanilla_plant(k, upper, wet, 2, 1) {
                        assert!(
                            s.name_props().0.starts_with("minecraft:"),
                            "{} stands in as {}",
                            p.id,
                            s.to_command_string()
                        );
                    }
                }
            }
            if !p.block.starts_with("minecraft:") {
                assert!(p.vanilla.starts_with("minecraft:"), "{} has no vanilla stand-in", p.id);
                assert!(
                    vanilla_plant(k, false, false, 1, 0).is_some(),
                    "{}'s stand-in {} isn't placed",
                    p.id,
                    p.vanilla
                );
            }
        }
        let at = |id: &str| plants.iter().position(|p| p.id == id).unwrap();
        assert_eq!(vanilla_plant(at("heather"), false, false, 1, 0).unwrap().name_props().0, "minecraft:bush");
        assert_eq!(vanilla_plant(at("tall_meadow_grass"), true, false, 1, 0), None);
        assert_eq!(
            vanilla_plant(at("reeds"), true, false, 1, 0).unwrap().to_command_string(),
            "minecraft:tall_grass[half=upper]"
        );
        assert_eq!(vanilla_plant(at("reeds"), false, true, 1, 0).unwrap().name_props().0, "minecraft:seagrass");
        assert_eq!(vanilla_plant(at("reeds"), true, true, 1, 0), None);
        assert_eq!(vanilla_plant(at("leaf_litter"), false, false, 4, 3).unwrap(), State::vanilla_litter(4, 3));
        assert!(vanilla_crop(at("wild_carrot")) && !vanilla_crop(at("heather")));
        // The poplars keep their autumn colours: 26.3 has them.
        assert_eq!(VANILLA_LEAVES[vanilla_leaf("red_poplar")], "red_poplar");
        assert_eq!(VANILLA_WOODS[VANILLA_WOOD_OF[WOODS.iter().position(|w| *w == "poplar").unwrap()]], "poplar");
    }

    #[test]
    fn bare_rock_above_the_snowline_has_the_biome_of_the_snow_round_it() {
        // Above the snowline, faces too steep to hold snow and rock standing out of it are bare
        // among the snow. Their biome decides the weather in game, so if it isn't the snow's, rain
        // and snow take turns across a peak. The snowline can be warmer than -2 °C, where other
        // cold ground turns snowy.
        for mat in [Material::Stone, Material::Andesite, Material::Tuff, Material::Basalt] {
            for temp in [0.0, -3.0, -10.0] {
                assert_eq!(
                    biome_for(temp, 800.0, mat, None, false, RockBiome::Snow),
                    biome_for(temp, 800.0, Material::Snow, None, false, RockBiome::Snow),
                    "{mat:?} at {temp} °C"
                );
            }
        }
    }

    #[test]
    fn bare_rock_below_the_snowline_has_the_biome_of_the_ground_round_it() {
        // At every temperature and rainfall, so no rock has weather of its own on a mountainside.
        for mat in [Material::Stone, Material::Andesite, Material::Tuff, Material::Basalt] {
            for temp in -12..12 {
                for precip in [200.0, 800.0, 1600.0] {
                    let biome = |mat| biome_for(temp as f32, precip, mat, None, false, RockBiome::Ground);
                    assert_eq!(biome(mat), biome(Material::Grass), "{mat:?} at {temp} °C, {precip} mm");
                }
            }
        }
    }

    #[test]
    fn bare_rock_keeps_its_own_biome_in_worlds_before_generation_3() {
        for generation in 0..=2 {
            for above_snowline in [false, true] {
                let rock = RockBiome::of(generation, above_snowline);
                for mat in [Material::Stone, Material::Andesite, Material::Tuff] {
                    assert_eq!(biome_for(-3.0, 800.0, mat, None, false, rock), "minecraft:stony_peaks");
                }
                assert_eq!(biome_for(-3.0, 800.0, Material::Basalt, None, false, rock), "minecraft:snowy_plains");
            }
        }
        assert_eq!(RockBiome::of(3, true), RockBiome::Snow);
        assert_eq!(RockBiome::of(3, false), RockBiome::Ground);
    }
}
