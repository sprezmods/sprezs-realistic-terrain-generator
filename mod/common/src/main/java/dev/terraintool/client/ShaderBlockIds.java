package dev.terraintool.client;

import dev.terraintool.TerrainTool;
import dev.terraintool.block.BranchBlock;
import dev.terraintool.block.FallenLogBlock;
import dev.terraintool.block.LayerBlock;
import dev.terraintool.block.TreeSaplingBlock;
import it.unimi.dsi.fastutil.objects.Object2IntMap;
import it.unimi.dsi.fastutil.objects.Object2IntOpenHashMap;
import java.util.Map;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.LeavesBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Shader packs sway grass, plants and leaves in the wind by block ID, from a list in the pack
 * that names vanilla blocks (and other mods'), never ours. When Iris loads a pack's IDs, ours
 * borrow the ID of the vanilla block they stand in for, so they wave (and are lit) the same.
 * Layers borrow their full block's, so a grass layer is lit as a grass block, and branches
 * their wood's log.
 */
public final class ShaderBlockIds {
	private static final Logger LOGGER = LoggerFactory.getLogger("terraintool");
	/** The vanilla block each of our plants stands in for, by our block's name (its path in the registry). */
	private static final Map<String, Block> LIKE = Map.ofEntries(
		Map.entry("meadow_grass", Blocks.SHORT_GRASS),
		Map.entry("wall_moss", Blocks.MOSS_CARPET),
		Map.entry("seedling", Blocks.SPRUCE_SAPLING),
		Map.entry("leaf_litter", Blocks.LEAF_LITTER),
		Map.entry("bush", Blocks.BUSH),
		Map.entry("moss", Blocks.MOSS_CARPET),
		Map.entry("golden_grass", Blocks.SHORT_GRASS),
		Map.entry("sedge", Blocks.SHORT_GRASS),
		Map.entry("cotton_grass", Blocks.SHORT_GRASS),
		// Drawn whole from the lower block (LowDoublePlantBlock), so they sway from the ground up.
		Map.entry("tall_meadow_grass", Blocks.SHORT_GRASS),
		Map.entry("tall_golden_grass", Blocks.SHORT_GRASS),
		Map.entry("reeds", Blocks.TALL_GRASS),
		Map.entry("bracken", Blocks.FERN),
		Map.entry("dead_bracken", Blocks.FERN),
		Map.entry("heather", Blocks.BUSH),
		Map.entry("bilberry", Blocks.BUSH),
		Map.entry("lupine", Blocks.CORNFLOWER),
		Map.entry("water_lily", Blocks.LILY_PAD),
		Map.entry("saguaro", Blocks.CACTUS),
		Map.entry("prickly_pear", Blocks.CACTUS),
		Map.entry("barrel_cactus", Blocks.CACTUS),
		Map.entry("cholla", Blocks.CACTUS),
		Map.entry("brittlebush", Blocks.BUSH),
		Map.entry("lady_fern", Blocks.FERN),
		Map.entry("ostrich_fern", Blocks.FERN),
		Map.entry("poppies", Blocks.POPPY),
		Map.entry("daisies", Blocks.OXEYE_DAISY),
		Map.entry("cornflowers", Blocks.CORNFLOWER),
		Map.entry("buttercups", Blocks.DANDELION),
		Map.entry("wood_anemone", Blocks.LILY_OF_THE_VALLEY),
		Map.entry("rushes", Blocks.SHORT_GRASS),
		Map.entry("cattails", Blocks.TALL_GRASS),
		Map.entry("foxglove", Blocks.SHORT_GRASS),
		Map.entry("sphagnum", Blocks.MOSS_CARPET),
		Map.entry("wild_carrot", Blocks.OXEYE_DAISY),
		Map.entry("wild_potato", Blocks.BUSH),
		Map.entry("sea_beet", Blocks.BUSH),
		Map.entry("wild_wheat", Blocks.SHORT_GRASS),
		Map.entry("reindeer_lichen", Blocks.MOSS_CARPET),
		Map.entry("lingonberry", Blocks.BUSH),
		Map.entry("moss_campion", Blocks.BUSH),
		Map.entry("tall_bluebell", Blocks.CORNFLOWER),
		Map.entry("fireweed", Blocks.LILAC),
		Map.entry("prickly_wild_rose", Blocks.BUSH),
		Map.entry("squashberry", Blocks.BUSH),
		Map.entry("interrupted_clubmoss", Blocks.FERN),
		Map.entry("arctic_dock", Blocks.TALL_GRASS),
		Map.entry("pagoda_buckwheat", Blocks.BUSH),
		Map.entry("burrobush", Blocks.BUSH),
		Map.entry("mojave_poppy", Blocks.POPPY),
		Map.entry("chia", Blocks.LILAC),
		Map.entry("frost_mat", Blocks.MOSS_CARPET),
		Map.entry("panamint_mariposa_lily", Blocks.CORNFLOWER),
		Map.entry("mule_fat", Blocks.TALL_GRASS),
		Map.entry("yellow_water_lily", Blocks.LILY_PAD),
		Map.entry("spatterdock", Blocks.LILY_PAD),
		Map.entry("woolly_cactus", Blocks.CACTUS),
		Map.entry("peacock_spikemoss", Blocks.MOSS_CARPET),
		Map.entry("white_beggarticks", Blocks.OXEYE_DAISY),
		Map.entry("mexican_ruellia", Blocks.CORNFLOWER),
		Map.entry("orange_osmanthus", Blocks.BUSH),
		Map.entry("sweet_olive", Blocks.BUSH),
		Map.entry("giant_milkweed", Blocks.TALL_GRASS),
		Map.entry("spiny_zilla", Blocks.BUSH),
		Map.entry("blue_crystalwort", Blocks.MOSS_CARPET),
		Map.entry("bladder_dock", Blocks.BUSH),
		Map.entry("atractylis_aristata", Blocks.BUSH),
		Map.entry("argel", Blocks.BUSH),
		Map.entry("desert_golden_daisy", Blocks.BUSH),
		Map.entry("yarrow", Blocks.OXEYE_DAISY),
		Map.entry("common_dandelion", Blocks.DANDELION),
		Map.entry("white_clover", Blocks.AZURE_BLUET),
		Map.entry("red_clover", Blocks.ALLIUM),
		Map.entry("perennial_cornflower", Blocks.CORNFLOWER),
		Map.entry("garlic_mustard", Blocks.LILY_OF_THE_VALLEY),
		Map.entry("ground_ivy", Blocks.MOSS_CARPET),
		Map.entry("selfheal", Blocks.CORNFLOWER),
		Map.entry("chicory", Blocks.LILAC),
		Map.entry("common_milkweed", Blocks.LILAC),
		Map.entry("yellow_and_white_monkeyflower", Blocks.DANDELION),
		Map.entry("bread_and_cheese", Blocks.BUSH),
		Map.entry("giant_sensitive_plant", Blocks.BUSH),
		Map.entry("colorado_four_oclock", Blocks.BUSH),
		Map.entry("narrowleaf_four_oclock", Blocks.BUSH),
		Map.entry("slender_lobed_four_oclock", Blocks.BUSH),
		Map.entry("viscid_four_oclock", Blocks.BUSH),
		Map.entry("white_four_oclock", Blocks.BUSH),
		Map.entry("wild_four_oclock", Blocks.BUSH),
		Map.entry("white_adders_mouth", Blocks.LILY_OF_THE_VALLEY),
		Map.entry("nits_and_lice", Blocks.DANDELION),
		Map.entry("purple_mouse_ears", Blocks.ALLIUM),
		Map.entry("st_andrews_cross", Blocks.BUSH),
		Map.entry("northern_prickly_ash", Blocks.TALL_GRASS),
		Map.entry("western_lily_of_the_valley", Blocks.LILY_OF_THE_VALLEY),
		Map.entry("european_lily_of_the_valley", Blocks.LILY_OF_THE_VALLEY),
		Map.entry("red_seeded_dandelion", Blocks.DANDELION),
		// Not the pumpkin and melon vines: their fruit would sway with the leaves.
		Map.entry("wild_sugarcane", Blocks.TALL_GRASS));

	private ShaderBlockIds() {
	}

	/** The pack's IDs with ours added; called by the Iris mixin as the IDs are set. */
	public static Object2IntMap<BlockState> withOurs(Object2IntMap<BlockState> ids) {
		if (ids == null || ids.isEmpty()) {
			return ids;
		}
		Object2IntOpenHashMap<BlockState> out = new Object2IntOpenHashMap<>(ids);
		out.defaultReturnValue(ids.defaultReturnValue());
		int added = 0;
		for (Block block : BuiltInRegistries.BLOCK) {
			var key = BuiltInRegistries.BLOCK.getKey(block);
			if (!key.getNamespace().equals(TerrainTool.MOD_ID)) {
				continue;
			}
			Block like = block instanceof LeavesBlock ? Blocks.OAK_LEAVES
					: block instanceof LayerBlock ? fullBlock(key.getPath())
					: block instanceof BranchBlock || block instanceof FallenLogBlock ? log(key.getPath())
					: block instanceof TreeSaplingBlock ? Blocks.OAK_SAPLING
					: LIKE.get(key.getPath());
			if (like == null) {
				continue;
			}
			for (BlockState state : block.getStateDefinition().getPossibleStates()) {
				BlockState vanilla = like.defaultBlockState();
				// Properties both have (a tall plant's half) carry over.
				for (Property<?> property : vanilla.getProperties()) {
					Property<?> ours = block.getStateDefinition().getProperty(property.getName());
					if (ours != null) {
						vanilla = with(vanilla, property, valueName(state, ours));
					}
				}
				// A pack that names our blocks itself keeps its own IDs.
				if (!ids.containsKey(state) && ids.containsKey(vanilla)) {
					out.put(state, ids.getInt(vanilla));
					added++;
				}
			}
		}
		LOGGER.info("Shader block IDs: {} of our block states share a vanilla block's ID", added);
		return out;
	}

	/** The full block a layer is a slice of: grass_layer is a grass block, sand_layer sand. */
	private static Block fullBlock(String layer) {
		String name = switch (layer) {
			case "grass_layer" -> "grass_block";
			case "moss_layer" -> "moss_block";
			default -> layer.replaceFirst("_layer$", "");
		};
		return BuiltInRegistries.BLOCK.getOptional(Identifier.withDefaultNamespace(name)).orElse(null);
	}

	/** The vanilla log of a branch's or fallen log's wood: oak_branch is an oak log. */
	private static Block log(String branch) {
		return BuiltInRegistries.BLOCK.getOptional(Identifier.withDefaultNamespace(branch.replaceFirst("_(branch|fallen_log)$", "_log"))).orElse(null);
	}

	/** A state's value of a property, by the name block states write it with ("upper", "3"). */
	private static <T extends Comparable<T>> String valueName(BlockState state, Property<T> property) {
		return property.getName(state.getValue(property));
	}

	/** The state with a property at the value of that name, or as it was if it has no such value. */
	private static <T extends Comparable<T>> BlockState with(BlockState state, Property<T> property, String value) {
		return property.getValue(value).map(v -> state.setValue(property, v)).orElse(state);
	}
}
