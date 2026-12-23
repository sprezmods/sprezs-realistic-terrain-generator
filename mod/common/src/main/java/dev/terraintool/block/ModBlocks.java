package dev.terraintool.block;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.BiFunction;
import java.util.function.Function;

import dev.terraintool.TerrainTool;
import net.minecraft.core.Registry;
import net.minecraft.core.particles.ColorParticleOption;
import net.minecraft.core.particles.ParticleOptions;
import net.minecraft.core.particles.ParticleTypes;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.ResourceKey;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.tags.BlockTags;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.DoubleHighBlockItem;
import net.minecraft.world.item.PlaceOnWaterBlockItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.BushBlock;
import net.minecraft.world.level.block.LilyPadBlock;
import net.minecraft.world.level.block.DoublePlantBlock;
import net.minecraft.world.level.block.LeafLitterBlock;
import net.minecraft.world.level.block.LeavesBlock;
import net.minecraft.world.level.block.MultifaceBlock;
import net.minecraft.world.level.block.TintedParticleLeavesBlock;
import net.minecraft.world.level.block.UntintedParticleLeavesBlock;
import net.minecraft.world.level.block.sounds.AmbientLeavesBlockSoundPlayer;
import net.minecraft.world.level.block.SoundType;
import net.minecraft.world.level.block.state.BlockBehaviour;
import net.minecraft.world.level.material.MapColor;
import net.minecraft.world.level.material.PushReaction;

/**
 * The layer blocks, one per surface material the terrain generator uses (plus dirt), and the
 * blocks trees are built from: branches per bark and foliage per leaf. Names, textures, loot
 * tables and tags are generated from the same lists by {@code tools/gen-resources.mjs}; keep
 * the two in step (and the exporter's lists in terrain-core's flora module).
 */
public final class ModBlocks {
	/** Every layer block by name (e.g. "grass_layer"), in creative-tab order. */
	public static final Map<String, LayerBlock> LAYERS = new LinkedHashMap<>();

	/** Grass: it spreads, dies back and takes bone meal as grass blocks do ({@link GrassLayerBlock}). */
	public static final LayerBlock GRASS_LAYER = layer("grass_layer", GrassLayerBlock::new,
			loose(MapColor.GRASS, SoundType.GRASS).strength(0.6F).randomTicks());
	/** Dirt: it turns to grass from grass nearby ({@link DirtLayerBlock}). */
	public static final LayerBlock DIRT_LAYER = layer("dirt_layer", DirtLayerBlock::new,
			loose(MapColor.DIRT, SoundType.GRAVEL).strength(0.5F).randomTicks());
	// The other loose ground: like grass and dirt, drawn and walked on smooth.
	public static final LayerBlock COARSE_DIRT_LAYER = soil("coarse_dirt_layer", MapColor.DIRT, SoundType.GRAVEL, 0.5F);
	public static final LayerBlock PODZOL_LAYER = soil("podzol_layer", MapColor.PODZOL, SoundType.GRAVEL, 0.5F);
	public static final LayerBlock MUD_LAYER = soil("mud_layer", MapColor.TERRACOTTA_CYAN, SoundType.MUD, 0.5F);
	public static final LayerBlock MOSS_LAYER = soil("moss_layer", MapColor.COLOR_GREEN, SoundType.MOSS, 0.1F);
	public static final LayerBlock SAND_LAYER = soil("sand_layer", MapColor.SAND, SoundType.SAND, 0.5F);
	public static final LayerBlock RED_SAND_LAYER = soil("red_sand_layer", MapColor.COLOR_ORANGE, SoundType.SAND, 0.5F);
	public static final LayerBlock GRAVEL_LAYER = soil("gravel_layer", MapColor.STONE, SoundType.GRAVEL, 0.6F);
	// Rock: drawn as boxes, its ledges crisp.
	public static final LayerBlock STONE_LAYER = rock("stone_layer", MapColor.STONE, SoundType.STONE, 1.5F, 6.0F);
	public static final LayerBlock ANDESITE_LAYER = rock("andesite_layer", MapColor.STONE, SoundType.STONE, 1.5F, 6.0F);
	public static final LayerBlock TUFF_LAYER = rock("tuff_layer", MapColor.TERRACOTTA_GRAY, SoundType.TUFF, 1.5F, 6.0F);
	public static final LayerBlock SMOOTH_BASALT_LAYER = rock("smooth_basalt_layer", MapColor.COLOR_BLACK, SoundType.BASALT, 1.25F, 4.2F);

	/** Branch blocks by bark ("oak" for terraintool:oak_branch). */
	public static final Map<String, BranchBlock> BRANCHES = new LinkedHashMap<>();
	/** Fallen logs by bark ("oak" for terraintool:oak_fallen_log). */
	public static final Map<String, FallenLogBlock> FALLEN_LOGS = new LinkedHashMap<>();
	/** Foliage blocks by leaf ("oak" for terraintool:oak_foliage). */
	public static final Map<String, LeavesBlock> FOLIAGE = new LinkedHashMap<>();
	/** Ground plants vanilla doesn't have, by name. */
	public static final Map<String, Block> PLANTS = new LinkedHashMap<>();
	/** Saplings by species: they grow the terrain generator's own trees ({@link TreeLibrary}). */
	public static final Map<String, TreeSaplingBlock> SAPLINGS = new LinkedHashMap<>();
	/** The generator's species, as in trees/species.json at the repository root (keep in step). */
	private static final String[] SPECIES = { "sugar_maple", "red_oak", "paper_birch", "eastern_white_pine", "balsam_fir",
			"red_spruce", "pinyon_pine", "utah_juniper", "umbrella_acacia", "black_spruce", "european_beech", "hawthorn",
			"norway_spruce", "scots_pine", "downy_birch", "white_willow", "quaking_aspen", "saguaro", "palo_verde", "velvet_mesquite",
			"tulip_poplar", "red_maple", "shagbark_hickory", "rhododendron", "japanese_cherry", "japanese_maple", "sugi",
			"japanese_red_pine", "coast_redwood", "douglas_fir", "bigleaf_maple", "red_alder", "stone_pine", "olive", "italian_cypress",
			"cork_oak", "red_mangrove", "black_mangrove", "buttonwood", "coconut_palm", "cabbage_palm", "gumbo_limbo", "sea_grape", "slash_pine",
			"date_palm", "bald_cypress", "european_larch", "dahurian_larch", "monterey_cypress", "coast_live_oak", "aleppo_pine", "deodar", "lodgepole_pine", "subalpine_fir", "eucalyptus", "sweet_chestnut", "sessile_oak", "strawberry_tree", "tamarisk", "polylepis", "cacao" };
	/** Ground plants tinted by the biome's grass colour (a separate texture for seed heads isn't). */
	public static final Map<String, Block> GRASS_TINTED = new LinkedHashMap<>();

	static {
		branch("oak", MapColor.PODZOL);
		branch("spruce", MapColor.COLOR_BROWN);
		branch("birch", MapColor.QUARTZ);
		branch("dark_oak", MapColor.COLOR_BROWN);
		branch("acacia", MapColor.STONE);
		branch("poplar", MapColor.TERRACOTTA_LIGHT_GRAY);
		branch("cherry", MapColor.TERRACOTTA_GRAY);
		branch("pale_oak", MapColor.STONE);
		branch("mangrove", MapColor.COLOR_RED);
		branch("jungle", MapColor.DIRT);

		// Leaves that take the biome's foliage colour (or a fixed tint) shed particles of that
		// colour; the others have their own particles, as their vanilla leaves do.
		// The mod's own foliage: its colours, see-through models, a tone per tree. The particle
		// colour is the leaves' middle green.
		toned("oak", 0xFF4D7232, false);
		toned("birch", 0xFF7EA544, false);
		toned("dark_oak", 0xFF365524, false);
		toned("acacia", 0xFF5E6F33, false);
		// Vanilla-textured leaves the generator doesn't use yet.
		tinted("jungle");
		untinted("cherry", 0.1F, ParticleTypes.CHERRY_LEAVES, AmbientLeavesBlockSoundPlayer.noAmbientSound(), SoundType.CHERRY_LEAVES);
		untinted("azalea", 0.01F, ColorParticleOption.create(ParticleTypes.TINTED_LEAVES, 0xFF706D2D),
				AmbientLeavesBlockSoundPlayer.noAmbientSound(), SoundType.AZALEA_LEAVES);
		untinted("pale_oak", 0.02F, ParticleTypes.PALE_OAK_LEAVES, AmbientLeavesBlockSoundPlayer.noAmbientSound(), SoundType.GRASS);
		AmbientLeavesBlockSoundPlayer poplar = AmbientLeavesBlockSoundPlayer.of(SoundEvents.POPLAR_LEAVES_AMBIENT,
				BlockTags.REQUIRED_FOR_POPLAR_LEAF_AMBIENCE);
		untinted("orange_poplar", 0.01F, ParticleTypes.ORANGE_POPLAR_LEAVES, poplar, SoundType.GRASS);
		untinted("red_poplar", 0.01F, ParticleTypes.RED_POPLAR_LEAVES, poplar, SoundType.GRASS);
		untinted("yellow_poplar", 0.01F, ParticleTypes.YELLOW_POPLAR_LEAVES, poplar, SoundType.GRASS);
		toned("mangrove", 0xFF4E7A2A, false);
		toned("spruce", 0xFF365532, true);
		toned("pine", 0xFF476947, false);
		toned("maple", 0xFF5E8A38, false);
		toned("beech", 0xFF6E9E41, false);
		toned("aspen", 0xFFC6B048, false);
		toned("hawthorn", 0xFF3C5C27, false);
		toned("juniper", 0xFF33553A, false);
		toned("willow", 0xFF788F3B, false);
		toned("fir", 0xFF2A4A2E, true);
		// Palm fronds and fan-palm leaves, reaching out from the crown as sprays do.
		toned("palm", 0xFF4A7D28, true);
		toned("fan_palm", 0xFF46792F, true);
		toned("larch", 0xFF748C31, true);

		// Low plants that behave like vanilla's bush: no collision, broken at a touch, spread
		// by bone meal.
		plant("heather", MapColor.COLOR_PURPLE);
		plant("cotton_grass", MapColor.PLANT);
		GRASS_TINTED.put("meadow_grass", plant("meadow_grass", MapColor.PLANT));
		plant("golden_grass", MapColor.SAND);
		plant("bracken", MapColor.PLANT);
		plant("dead_bracken", MapColor.COLOR_ORANGE);
		plant("sedge", MapColor.PLANT);
		plant("lupine", MapColor.COLOR_BLUE);
		plant("bilberry", MapColor.PLANT);
		GRASS_TINTED.put("tall_meadow_grass", tall("tall_meadow_grass", LowDoublePlantBlock::new, MapColor.PLANT));
		tall("tall_golden_grass", LowDoublePlantBlock::new, MapColor.SAND);
		tall("reeds", ReedsBlock::new, MapColor.PLANT);
		lily("water_lily");
		// Desert plants, on sand and dry soil; the spiny ones prick what walks into them.
		desert("prickly_pear", MapColor.PLANT, true, 14, 12);
		desert("barrel_cactus", MapColor.PLANT, true, 10, 11);
		desert("cholla", MapColor.TERRACOTTA_WHITE, true, 12, 14);
		desert("brittlebush", MapColor.COLOR_YELLOW, false, 14, 10);
		tall("ocotillo", p -> new DesertDoublePlantBlock(p, true), MapColor.PLANT);
		// Ferns and field flowers of our own, and plants of the woods, meadows and wetlands.
		plant("lady_fern", MapColor.PLANT);
		tall("ostrich_fern", LowDoublePlantBlock::new, MapColor.PLANT);
		plant("poppies", MapColor.COLOR_RED);
		plant("daisies", MapColor.SNOW);
		plant("cornflowers", MapColor.COLOR_BLUE);
		plant("buttercups", MapColor.COLOR_YELLOW);
		plant("wood_anemone", MapColor.SNOW);
		plant("bush", MapColor.PLANT);
		flat("moss", MapColor.COLOR_GREEN);
		Block litter = register("leaf_litter", LeafLitterBlock::new, BlockBehaviour.Properties.of().mapColor(MapColor.COLOR_BROWN).replaceable()
				.noCollision().sound(SoundType.LEAF_LITTER).pushReaction(PushReaction.POPPED));
		dev.terraintool.platform.Platform.get().flammable(litter, 60, 100);
		PLANTS.put("leaf_litter", litter);
		Block seedling = register("seedling", SeedlingBlock::new, plantProperties(MapColor.PLANT));
		dev.terraintool.platform.Platform.get().flammable(seedling, 60, 100);
		PLANTS.put("seedling", seedling);
		plant("rushes", MapColor.PLANT);
		tall("cattails", ReedsBlock::new, MapColor.PLANT);
		tall("foxglove", LowDoublePlantBlock::new, MapColor.COLOR_PINK);
		plant("sphagnum", MapColor.COLOR_LIGHT_GREEN);
		// Wild food plants: their crop's food or seeds to farm with (the vines with their fruit).
		plant("wild_carrot", MapColor.SNOW);
		plant("wild_potato", MapColor.PLANT);
		plant("sea_beet", MapColor.PLANT);
		plant("wild_wheat", MapColor.COLOR_YELLOW);
		tall("wild_sugarcane", ReedsBlock::new, MapColor.PLANT);
		plant("pumpkin_vine", MapColor.COLOR_ORANGE);
		plant("melon_vine", MapColor.COLOR_LIGHT_GREEN);
		// The floor of dry boreal forest and tundra.
		plant("reindeer_lichen", MapColor.TERRACOTTA_WHITE);
		plant("lingonberry", MapColor.PLANT);
		// Wild flowers and shrubs of the continents' own floras, drawn by hand (art/). Those of dry or
		// stony ground are desert plants, so they stand on sand and gravel.
		desert("moss_campion", MapColor.COLOR_GREEN, false, 14, 8);
		plant("tall_bluebell", MapColor.COLOR_BLUE);
		tall("fireweed", DoublePlantBlock::new, MapColor.COLOR_PINK);
		plant("prickly_wild_rose", MapColor.COLOR_PINK);
		plant("squashberry", MapColor.COLOR_RED);
		plant("interrupted_clubmoss", MapColor.COLOR_YELLOW);
		tall("arctic_dock", DoublePlantBlock::new, MapColor.PLANT);
		desert("pagoda_buckwheat", MapColor.COLOR_RED, false, 12, 14);
		desert("burrobush", MapColor.TERRACOTTA_LIGHT_GREEN, false, 14, 10);
		desert("mojave_poppy", MapColor.COLOR_YELLOW, false, 10, 15);
		tall("chia", p -> new DesertDoublePlantBlock(p, false), MapColor.COLOR_PURPLE);
		flat("frost_mat", MapColor.SNOW);
		desert("panamint_mariposa_lily", MapColor.COLOR_MAGENTA, false, 10, 15);
		tall("mule_fat", p -> new DesertDoublePlantBlock(p, false), MapColor.PLANT);
		lily("yellow_water_lily");
		lily("spatterdock");
		desert("woolly_cactus", MapColor.SNOW, true, 14, 13);
		flat("peacock_spikemoss", MapColor.COLOR_CYAN);
		plant("white_beggarticks", MapColor.SNOW);
		plant("mexican_ruellia", MapColor.COLOR_PURPLE);
		plant("orange_osmanthus", MapColor.COLOR_ORANGE);
		plant("sweet_olive", MapColor.PLANT);
		tall("giant_milkweed", p -> new DesertDoublePlantBlock(p, false), MapColor.PLANT);
		desert("spiny_zilla", MapColor.COLOR_PURPLE, true, 14, 12);
		flat("blue_crystalwort", MapColor.COLOR_LIGHT_GREEN);
		desert("bladder_dock", MapColor.COLOR_RED, false, 12, 16);
		desert("atractylis_aristata", MapColor.COLOR_YELLOW, true, 14, 12);
		desert("argel", MapColor.PLANT, false, 14, 13);
		desert("desert_golden_daisy", MapColor.COLOR_YELLOW, false, 14, 11);
		plant("yarrow", MapColor.SNOW);
		plant("common_dandelion", MapColor.SNOW);
		plant("white_clover", MapColor.SNOW);
		plant("red_clover", MapColor.COLOR_PINK);
		plant("perennial_cornflower", MapColor.COLOR_BLUE);
		plant("garlic_mustard", MapColor.SNOW);
		flat("ground_ivy", MapColor.COLOR_GREEN);
		plant("selfheal", MapColor.COLOR_PURPLE);
		tall("chicory", DoublePlantBlock::new, MapColor.COLOR_LIGHT_BLUE);
		tall("common_milkweed", DoublePlantBlock::new, MapColor.COLOR_PINK);
		plant("yellow_and_white_monkeyflower", MapColor.COLOR_YELLOW);
		desert("bread_and_cheese", MapColor.COLOR_RED, false, 14, 16);
		plant("giant_sensitive_plant", MapColor.COLOR_PINK);
		desert("colorado_four_oclock", MapColor.COLOR_MAGENTA, false, 14, 7);
		desert("narrowleaf_four_oclock", MapColor.PLANT, false, 12, 16);
		desert("slender_lobed_four_oclock", MapColor.SNOW, false, 14, 11);
		desert("viscid_four_oclock", MapColor.COLOR_PURPLE, false, 12, 14);
		desert("white_four_oclock", MapColor.PLANT, false, 12, 16);
		plant("wild_four_oclock", MapColor.COLOR_MAGENTA);
		plant("white_adders_mouth", MapColor.PLANT);
		plant("nits_and_lice", MapColor.COLOR_YELLOW);
		plant("purple_mouse_ears", MapColor.COLOR_MAGENTA);
		desert("st_andrews_cross", MapColor.COLOR_YELLOW, false, 14, 12);
		tall("northern_prickly_ash", DoublePlantBlock::new, MapColor.PLANT);
		plant("western_lily_of_the_valley", MapColor.SNOW);
		plant("european_lily_of_the_valley", MapColor.SNOW);
		plant("red_seeded_dandelion", MapColor.COLOR_YELLOW);
		for (String species : SPECIES) {
			sapling(species);
		}
	}

	/** Registers a species' sapling ("red_oak_sapling"); the saguaro's is the one that grows on dry ground. */
	private static void sapling(String species) {
		TreeSaplingBlock block = register(species + "_sapling", p -> new TreeSaplingBlock(p, species, species.equals("saguaro")),
				BlockBehaviour.Properties.of().mapColor(MapColor.PLANT).noCollision().randomTicks().instabreak().sound(SoundType.GRASS)
						.pushReaction(PushReaction.POPPED));
		SAPLINGS.put(species, block);
	}

	/** Moss on the side of a trunk or a rock, on any faces of its block (like glow lichen). */
	public static final MultifaceBlock WALL_MOSS = register("wall_moss", MultifaceBlock::new, BlockBehaviour.Properties.of()
			.mapColor(MapColor.PLANT).replaceable().noCollision().strength(0.2F).sound(SoundType.MOSS_CARPET).ignitedByLava()
			.pushReaction(PushReaction.POPPED));

	/** Saguaro cactus, grown by the terrain generator as trunks with arms. */
	public static final SaguaroBlock SAGUARO = register("saguaro", SaguaroBlock::new, BlockBehaviour.Properties.of().mapColor(MapColor.PLANT)
			.strength(0.4F).sound(SoundType.WOOL).noOcclusion().pushReaction(PushReaction.POPPED));

	private ModBlocks() {}

	/** Registers a bark's branch and fallen log ("oak_branch", "oak_fallen_log"), both burning as logs do. */
	private static void branch(String wood, MapColor color) {
		// Mangrove roots stand in water.
		BranchBlock block = register(wood + "_branch", wood.equals("mangrove") ? WetBranchBlock::new : BranchBlock::new,
				BlockBehaviour.Properties.of().mapColor(color).strength(2.0F).sound(SoundType.WOOD).ignitedByLava().noOcclusion());
		dev.terraintool.platform.Platform.get().flammable(block, 5, 5);
		BRANCHES.put(wood, block);
		FallenLogBlock fallen = register(wood + "_fallen_log", FallenLogBlock::new,
				BlockBehaviour.Properties.of().mapColor(color).strength(2.0F).sound(SoundType.WOOD).ignitedByLava().noOcclusion());
		dev.terraintool.platform.Platform.get().flammable(fallen, 5, 5);
		FALLEN_LOGS.put(wood, fallen);
	}

	/**
	 * Registers the mod's own foliage for a leaf ({@link FoliageBlock}), shedding leaf particles of
	 * {@code particleColour} (ARGB). {@code needles}: sprays that face out from the trunk
	 * ({@link NeedleFoliageBlock}).
	 */
	private static void toned(String leaf, int particleColour, boolean needles) {
		ParticleOptions particle = ColorParticleOption.create(ParticleTypes.TINTED_LEAVES, particleColour);
		AmbientLeavesBlockSoundPlayer quiet = AmbientLeavesBlockSoundPlayer.noAmbientSound();
		foliage(leaf, needles ? p -> new NeedleFoliageBlock(0.01F, particle, quiet, p) : p -> new FoliageBlock(0.01F, particle, quiet, p),
				SoundType.GRASS);
	}

	/** Registers foliage that is vanilla's biome-tinted leaves, its particles tinted as it is. */
	private static void tinted(String leaf) {
		foliage(leaf, p -> new TintedParticleLeavesBlock(0.01F, p), SoundType.GRASS);
	}

	/** Registers foliage that is vanilla's leaves with a particle and an ambient sound of their own. */
	private static void untinted(String leaf, float particleChance, ParticleOptions particle, AmbientLeavesBlockSoundPlayer ambient,
			SoundType sound) {
		foliage(leaf, p -> new UntintedParticleLeavesBlock(particleChance, particle, ambient, p), sound);
	}

	/** Registers a leaf's foliage ("oak_foliage") with vanilla leaves' properties, burning as leaves do. */
	private static void foliage(String leaf, Function<BlockBehaviour.Properties, LeavesBlock> factory, SoundType sound) {
		// As vanilla leaves.
		LeavesBlock block = register(leaf + "_foliage", factory, BlockBehaviour.Properties.of().mapColor(MapColor.PLANT).strength(0.2F)
				.randomTicks().sound(sound).noOcclusion().isValidSpawn((state, level, pos, type) -> false)
				.isSuffocating((state, level, pos) -> false).ignitedByLava()
				.pushReaction(PushReaction.POPPED).isRedstoneConductor((state, level, pos) -> false));
		dev.terraintool.platform.Platform.get().flammable(block, 30, 60);
		FOLIAGE.put(leaf, block);
	}

	/** Registers a low plant that behaves as vanilla's bush and burns as short grass does. */
	private static Block plant(String name, MapColor color) {
		Block block = register(name, BushBlock::new, plantProperties(color));
		dev.terraintool.platform.Platform.get().flammable(block, 60, 100);
		PLANTS.put(name, block);
		return block;
	}

	/**
	 * Registers a desert plant ({@link DesertPlantBlock}), its outline {@code width} by {@code height}
	 * pixels. It isn't made flammable, as the low and the tall plants are.
	 */
	private static Block desert(String name, MapColor color, boolean spiny, double width, double height) {
		Block block = register(name, p -> new DesertPlantBlock(p, spiny, width, height), plantProperties(color));
		PLANTS.put(name, block);
		return block;
	}

	/** Registers a plant lying flat on the ground ({@link MossBlock}), on soil or rock. */
	private static void flat(String name, MapColor color) {
		// A carpet: no random offset, or its edges would hang over the next block.
		Block block = register(name, MossBlock::new, plantProperties(color).sound(SoundType.MOSS_CARPET)
				.offsetType(BlockBehaviour.OffsetType.NONE));
		dev.terraintool.platform.Platform.get().flammable(block, 60, 100);
		PLANTS.put(name, block);
	}

	/** Registers a plant floating on water, as vanilla's lily pad does. */
	private static void lily(String name) {
		Block block = register(name, LilyPadBlock::new, BlockBehaviour.Properties.of().mapColor(MapColor.PLANT).instabreak()
				.sound(SoundType.LILY_PAD).noOcclusion().pushReaction(PushReaction.POPPED), PlaceOnWaterBlockItem::new);
		PLANTS.put(name, block);
	}

	/** A plant two blocks tall. */
	private static Block tall(String name, Function<BlockBehaviour.Properties, ? extends Block> factory, MapColor color) {
		Block block = register(name, factory, plantProperties(color), DoubleHighBlockItem::new);
		dev.terraintool.platform.Platform.get().flammable(block, 60, 100);
		PLANTS.put(name, block);
		return block;
	}

	/**
	 * A ground plant's properties: no collision, replaceable, broken at a touch, and standing a
	 * little off the middle of its block as vanilla's grass does.
	 */
	private static BlockBehaviour.Properties plantProperties(MapColor color) {
		return BlockBehaviour.Properties.of().mapColor(color).replaceable().noCollision().instabreak().sound(SoundType.GRASS)
				.offsetType(BlockBehaviour.OffsetType.XZ).ignitedByLava().pushReaction(PushReaction.POPPED);
	}

	/**
	 * Registers a layer of loose ground (drawn and walked on smooth); {@code strength} is its
	 * hardness and blast resistance.
	 */
	private static LayerBlock soil(String name, MapColor color, SoundType sound, float strength) {
		return layer(name, LayerBlock::new, loose(color, sound).strength(strength));
	}

	/**
	 * Registers a rock layer: drawn as a box, and dropping only to the right tool, which is how
	 * {@link SmoothGround} tells rock from loose ground.
	 */
	private static LayerBlock rock(String name, MapColor color, SoundType sound, float strength, float resistance) {
		return layer(name, LayerBlock::new, base(color, sound).strength(strength, resistance).requiresCorrectToolForDrops());
	}

	/**
	 * Loose ground (soil, sand, gravel): never suffocating, as snow isn't. A full one's box is a
	 * full block, which would make it so; but its collision follows the smooth ground and reaches
	 * past its block on slopes, and a player whose feet are in a suffocating block is pushed out
	 * sideways: running uphill, they were held back at every step.
	 */
	private static BlockBehaviour.Properties loose(MapColor color, SoundType sound) {
		return base(color, sound).isSuffocating((state, level, pos) -> false);
	}

	/** What every layer has: its map colour, its sound, and mobs spawning on it. */
	private static BlockBehaviour.Properties base(MapColor color, SoundType sound) {
		// Mobs spawn on top of any layer, not only on a full (sturdy) face; the spawn tags
		// then decide which animals, as they do for the full blocks.
		return BlockBehaviour.Properties.of().mapColor(color).sound(sound).isValidSpawn((state, level, pos, type) -> true);
	}

	/** Registers a layer block and lists it in {@link #LAYERS}. */
	private static LayerBlock layer(String name, Function<BlockBehaviour.Properties, LayerBlock> factory,
			BlockBehaviour.Properties properties) {
		LayerBlock block = register(name, factory, properties);
		LAYERS.put(name, block);
		return block;
	}

	/** Registers a block as terraintool:{@code name}, and a plain block item for it under the same name. */
	private static <B extends Block> B register(String name, Function<BlockBehaviour.Properties, B> factory,
			BlockBehaviour.Properties properties) {
		return register(name, factory, properties, BlockItem::new);
	}

	/** Registers a block as terraintool:{@code name}, and under the same name the item {@code item} makes. */
	private static <B extends Block> B register(String name, Function<BlockBehaviour.Properties, B> factory,
			BlockBehaviour.Properties properties, BiFunction<Block, Item.Properties, ? extends Item> item) {
		ResourceKey<Block> blockKey = ResourceKey.create(Registries.BLOCK, TerrainTool.id(name));
		B block = Registry.register(BuiltInRegistries.BLOCK, blockKey, factory.apply(properties.setId(blockKey)));
		ResourceKey<Item> itemKey = ResourceKey.create(Registries.ITEM, TerrainTool.id(name));
		Registry.register(BuiltInRegistries.ITEM, itemKey, item.apply(block, new Item.Properties().setId(itemKey).useBlockDescriptionPrefix()));
		return block;
	}

	/** Forces the static initialisers above to run during mod initialisation. */
	public static void init() {}
}
