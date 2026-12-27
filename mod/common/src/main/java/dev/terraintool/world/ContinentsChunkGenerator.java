package dev.terraintool.world;

import java.util.ArrayList;
import java.util.BitSet;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.Optional;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.stream.Collectors;
import java.util.stream.Stream;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.datafixers.util.Pair;
import com.mojang.serialization.MapCodec;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import dev.terraintool.TerrainTool;
import dev.terraintool.block.LayerBlock;
import dev.terraintool.block.SmoothGround;
import dev.terraintool.mixin.ChunkGeneratorAccess;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.HolderSet;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.TagParser;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.NaturalSpawner;
import net.minecraft.world.level.NoiseColumn;
import net.minecraft.world.level.StructureManager;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeManager;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.biome.FeatureSorter;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.level.levelgen.GenerationStep;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.RandomState;
import net.minecraft.world.level.levelgen.RandomSupport;
import net.minecraft.world.level.levelgen.Beardifier;
import net.minecraft.world.level.levelgen.WorldgenRandom;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.level.levelgen.blending.Blender;
import net.minecraft.world.level.levelgen.densityfunction.SamplerContext;
import net.minecraft.world.level.levelgen.placement.FeaturePlacer;
import net.minecraft.world.level.levelgen.placement.PlacedFeature;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.levelgen.structure.Structure;
import net.minecraft.world.level.levelgen.structure.StructureSet;
import net.minecraft.world.level.levelgen.structure.StructureStart;
import net.minecraft.world.level.levelgen.structure.PoolElementStructurePiece;
import net.minecraft.world.level.levelgen.structure.TerrainAdjustment;
import net.minecraft.world.level.levelgen.structure.pools.StructureTemplatePool;
import net.minecraft.world.level.levelgen.structure.templatesystem.StructureTemplateManager;
import net.minecraft.world.level.Level;
import net.minecraft.util.Mth;
import net.minecraft.util.RandomSource;
import net.minecraft.util.random.WeightedList;
import net.minecraft.world.attribute.EnvironmentAttributes;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.entity.SpawnGroupData;
import net.minecraft.world.entity.SpawnPlacements;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.ServerLevelAccessor;
import net.minecraft.world.level.biome.MobSpawnSettings;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The world of continents (terrain-core's {@code World}, through {@link TerrainWorld}): each
 * chunk's ground, water, trees and plants as the exporter writes them, from the generator. The
 * world is opened from the seed on first use, so nothing needs setting up first.
 *
 * <p>Vanilla's decoration (its trees, flowers, ores, lakes) and structures are left out: the
 * generator plants its own trees and plants and lays out its own structures (their blocks come
 * with the chunk's; their chests' loot, signs' words and the like are set on their block
 * entities here, their animals and boats spawned with the chunk's first animals). Other mods'
 * ores are placed as vanilla would place them, in the biomes they were added to. Animals spawn
 * as vanilla's do, at generation and after, but from each continent's own fauna ({@link Fauna})
 * rather than by biome.
 *
 * <p>A new world's player's choices on the Customize screen ({@link ContinentsSettings}) ride
 * along with the generator, to be applied to the world's definition when it is first opened.
 */
public class ContinentsChunkGenerator extends ChunkGenerator {
	/**
	 * As a world's dimension keeps it (type {@code terraintool:continents}): its biome source, and
	 * under {@code settings} what its creator chose on the Customize screen, if anything.
	 */
	public static final MapCodec<ContinentsChunkGenerator> CODEC = RecordCodecBuilder.mapCodec(i -> i.group(
			BiomeSource.CODEC.fieldOf("biome_source").forGetter(g -> g.biomeSource),
			ContinentsSettings.CODEC.optionalFieldOf("settings").forGetter(g -> g.settings))
			.apply(i, i.stable(ContinentsChunkGenerator::new)));

	private static final Logger LOGGER = LoggerFactory.getLogger("terraintool");
	/** The sea level the game is told (vanilla's). */
	private static final int SEA_LEVEL = 63;
	/** The heightmaps a chunk gets once its terrain is in (those vanilla's generator fills at that step). */
	private static final Set<Heightmap.Types> HEIGHTMAPS = EnumSet.of(Heightmap.Types.OCEAN_FLOOR_WG, Heightmap.Types.WORLD_SURFACE_WG);

	private final Optional<ContinentsSettings> settings;

	/**
	 * {@code biomeSource}: a {@link ContinentsBiomeSource}, as the world preset pairs them;
	 * {@code settings}: what the world's creator chose on the Customize screen, if anything.
	 */
	public ContinentsChunkGenerator(BiomeSource biomeSource, Optional<ContinentsSettings> settings) {
		super(biomeSource);
		this.settings = settings;
	}

	/** What the world's creator chose on the Customize screen, if they did. */
	public Optional<ContinentsSettings> settings() {
		return settings;
	}

	@Override
	protected MapCodec<? extends ChunkGenerator> codec() {
		return CODEC;
	}

	/** The world for the game's seed and this level's height, opened if it isn't yet. */
	private TerrainWorld world(RandomState random, LevelHeightAccessor level) {
		return TerrainWorld.get(random.seed(), level.getMinY(), level.getHeight(), settings);
	}

	/** The biome source, which the world preset makes one of ours. */
	private ContinentsBiomeSource source() {
		return (ContinentsBiomeSource) biomeSource;
	}

	/** The world's own definition's choice of vanilla's structures (opened from the seed if need be). */
	private VanillaStructures vanilla(RandomState random) {
		TerrainWorld w = TerrainWorld.current();
		if (w == null || w.seed != random.seed()) {
			w = TerrainWorld.get(random.seed(), -64, 1088, settings);
		}
		return w.vanilla;
	}

	/**
	 * Vanilla's structures the world has, each at its rate (none by default: then none are
	 * searched for across the world at its start).
	 */
	@Override
	public ChunkGeneratorStructureState createState(HolderLookup<StructureSet> sets, RandomState random, long seed) {
		VanillaStructures v = vanilla(random);
		if (!v.any()) {
			return ChunkGeneratorStructureState.createForFlat(random, seed, ChunkPos.ZERO, biomeSource, Stream.empty());
		}
		return ChunkGeneratorStructureState.createForFlat(random, seed, getOrigin(random), biomeSource, v.sets(sets));
	}

	/** Where players first appear: dry land on the spawn continent. */
	@Override
	public ChunkPos getOrigin(RandomState random) {
		TerrainWorld w = TerrainWorld.current();
		if (w == null || w.seed != random.seed()) {
			w = TerrainWorld.get(random.seed(), -64, 1088, settings);
		}
		int[] s = w.spawn();
		return s == null ? ChunkPos.ZERO : new ChunkPos(s[0] >> 4, s[2] >> 4);
	}

	/**
	 * The chunk's biomes as the generator gives them, by 4 × 4 × 4 blocks ({@link TerrainWorld#biomes3d}):
	 * no noise is sampled.
	 */
	@Override
	public CompletableFuture<ChunkAccess> createBiomes(RandomState random, Blender blender, StructureManager structures, ChunkAccess chunk) {
		TerrainWorld w = world(random, chunk);
		ChunkPos pos = chunk.getPos();
		long t0 = Profile.start();
		byte[] b = w.biomes3d(pos.x(), pos.z());
		ContinentsBiomeSource src = source();
		int qy0 = w.minY >> 2, layers = b.length / 16;
		chunk.fillBiomesFromNoise((qx, qy, qz) -> src.holder(b[Math.clamp(qy - qy0, 0, layers - 1) * 16 + (qz & 3) * 4 + (qx & 3)]));
		Profile.add(Profile.BIOMES, t0);
		return CompletableFuture.completedFuture(chunk);
	}

	/**
	 * The chunk's blocks as the generator wrote them (its trees, plants and structures with its
	 * ground), set into its sections: springs are marked to start flowing, the structures' block
	 * entities are made, and the ground is fitted to vanilla's structures in worlds that fit it.
	 */
	@Override
	public CompletableFuture<ChunkAccess> buildTerrain(ChunkAccess chunk, Blender blender, RandomState random, StructureManager structures,
			BiomeManager biomes, WorldGenRegion region, Set<Holder<Biome>> used) {
		TerrainWorld w = world(random, chunk);
		ChunkPos pos = chunk.getPos();
		long t0 = Profile.start();
		TerrainWorld.Chunk c = w.chunk(pos.x(), pos.z());
		Profile.add(Profile.NATIVE_CHUNK, t0);
		long t1 = Profile.start();
		int minY = w.minY;
		int top = Math.min(c.top(), minY + w.height);
		LevelChunkSection[] sections = chunk.getSections();
		for (LevelChunkSection s : sections) {
			s.acquire();
		}
		List<int[]> blockEntities = null;
		try {
			int air = blockAir();
			int x0 = pos.getMinBlockX(), z0 = pos.getMinBlockZ();
			for (int y = minY; y < top; y++) {
				LevelChunkSection section = sections[chunk.getSectionIndex(y)];
				int base = (y - minY) * 256;
				int ly = y & 15;
				for (int i = 0; i < 256; i++) {
					int id = c.state(base + i);
					if (id != air) {
						section.setBlockState(i & 15, ly, i >> 4, w.state(id), false);
						if (w.flows(id)) {
							// A spring or a stream: flowing once the chunk is in the world.
							chunk.markPosForPostProcessing(new BlockPos(x0 + (i & 15), y, z0 + (i >> 4)));
						}
						if (w.hasBlockEntity(id)) {
							if (blockEntities == null) {
								blockEntities = new ArrayList<>();
							}
							blockEntities.add(new int[] { x0 + (i & 15), y, z0 + (i >> 4), id });
						}
					}
				}
			}
		} finally {
			for (LevelChunkSection s : sections) {
				s.release();
			}
		}
		if (blockEntities != null) {
			addBlockEntities(w, chunk, blockEntities);
		}
		if (Profile.ON) {
			Profile.add(Profile.FILL, t1);
			Profile.CHUNKS.incrementAndGet();
		}
		if (w.vanilla.any() && w.vanilla.fit()) {
			adaptToStructures(w, chunk, structures, w.vanilla.smooth(), w.vanilla.generation());
		}
		Heightmap.primeHeightmaps(chunk, HEIGHTMAPS);
		return CompletableFuture.completedFuture(chunk);
	}

	/**
	 * The ground fitted to vanilla's structures in the chunk, as vanilla's own generator fits its
	 * terrain to them (their "beard", {@link Beardifier}): under a village's houses and paths the
	 * ground is filled up to their floor, over them it is cut away, each eased into the land round
	 * about over a dozen blocks; and our trees and plants are cleared where their pieces will
	 * stand. The ground's own slope counts as vanilla's terrain density would: a block's worth of
	 * height a twelfth.
	 *
	 * With {@code smooth} (worlds made after 0.27.0): the ground the easing raised or cut is topped with the column's own
	 * smooth layer, as many eighths high as the ground's line crosses that block, so its slopes are
	 * drawn smooth like the land round them (topped with whole blocks they were stairs of grass
	 * blocks round every village); under a village's or outpost's rigid pieces (houses, wells,
	 * towers) the ground is filled right up to the piece's floor (the easing fills only a dozen
	 * blocks or so, and on a steep hill a house stood partly in the air), topped there with a whole
	 * block; and the fill is a whole block of the ground under the top, not a stack of full-height
	 * layers. (The top isn't made a whole block under every piece's box, streets included: that
	 * turns a village's smooth ground into steps.)
	 */
	private static void adaptToStructures(TerrainWorld w, ChunkAccess chunk, StructureManager structures, boolean smooth, int generation) {
		Beardifier beard = Beardifier.forStructuresInChunk(structures, chunk.getPos());
		if (beard == Beardifier.EMPTY) {
			return;
		}
		List<BoundingBox> boxes = new ArrayList<>(), floors = new ArrayList<>();
		for (StructureStart start : structures.startsForStructure(chunk.getPos().x(), chunk.getPos().z(), s -> s.terrainAdaptation() != TerrainAdjustment.NONE)) {
			TerrainAdjustment adapt = start.getStructure().terrainAdaptation();
			boolean founded = adapt == TerrainAdjustment.BEARD_THIN || adapt == TerrainAdjustment.BEARD_BOX;
			for (var piece : start.getPieces()) {
				if (piece.isCloseToChunk(chunk.getPos(), 4)) {
					boxes.add(piece.getBoundingBox().inflatedBy(4));
				}
				// Only under rigid pieces: streets and fields follow the ground already, and filling
				// their boxes raised flat rectangles of ground.
				if (smooth && founded && piece.isCloseToChunk(chunk.getPos(), 0) && piece instanceof PoolElementStructurePiece pool
						&& pool.getElement().getProjection() == StructureTemplatePool.Projection.RIGID) {
					floors.add(piece.getBoundingBox());
				}
			}
		}
		ChunkPos pos = chunk.getPos();
		int x0 = pos.getMinBlockX(), z0 = pos.getMinBlockZ();
		int minY = chunk.getMinY(), maxY = chunk.getMaxY();
		BlockPos.MutableBlockPos at = new BlockPos.MutableBlockPos();
		BlockState air = Blocks.AIR.defaultBlockState(), water = Blocks.WATER.defaultBlockState();
		for (int lz = 0; lz < 16; lz++) {
			for (int lx = 0; lx < 16; lx++) {
				int x = x0 + lx, z = z0 + lz;
				int ground = w.ground(x, z, false), surface = w.ground(x, z, true);
				if (generation >= 3 && surface <= ground) {
					// No water stands on this column, so what is cut out of it is left dry (its surface is
					// its ground, which every cut block is under). Before generation 3 it was flooded.
					surface = Integer.MIN_VALUE;
				}
				BlockState top = chunk.getBlockState(at.set(x, ground - 1, z));
				// What fills: the first whole block under the top (snow for ice: a glacier's or the sea
				// ice's), and over it the top itself if it is whole (turf, snow).
				BlockState fill = null, topFill = null;
				for (int y = ground - 1; y >= Math.max(minY, ground - 6) && fill == null; y--) {
					BlockState s = chunk.getBlockState(at.set(x, y, z));
					if (s.isCollisionShapeFullBlock(chunk, at) && !(smooth && s.getBlock() instanceof LayerBlock)) {
						fill = s.is(net.minecraft.tags.BlockTags.ICE) ? Blocks.SNOW_BLOCK.defaultBlockState() : s;
						if (y == ground - 1) {
							topFill = fill;
						}
					}
				}
				if (fill == null) {
					fill = Blocks.DIRT.defaultBlockState();
				}
				if (topFill == null) {
					topFill = fill.is(Blocks.DIRT) ? Blocks.GRASS_BLOCK.defaultBlockState() : fill;
				}
				boolean under = inside(boxes, x, z);
				// The highest floor of a rigid piece standing over this column.
				int floor = Integer.MIN_VALUE;
				for (BoundingBox b : floors) {
					if (b.minX() <= x && x <= b.maxX() && b.minZ() <= z && z <= b.maxZ()) {
						floor = Math.max(floor, b.minY());
					}
				}
				int lo = Math.max(minY, ground - 16), hi = Math.min(maxY, Math.max(ground + 40, floor));
				boolean[] solidAt = new boolean[hi - lo + 1];
				float[] dens = new float[hi - lo + 1];
				for (int y = lo; y <= hi; y++) {
					float v = y <= ground + 24 ? beard.sampleValue(null, x, y, z) : 0f;
					dens[y - lo] = (ground - y - 0.5f) / 12f + v;
					solidAt[y - lo] = dens[y - lo] > 0 || y < floor;
				}
				if (smooth && ground >= lo && ground <= hi && solidAt[ground - lo] && top.getBlock() instanceof LayerBlock) {
					// Raised: the old top, a layer, buried under the new ground as a whole block.
					chunk.setBlockState(at.set(x, ground - 1, z), fill, 0);
				}
				for (int y = lo; y <= hi; y++) {
					boolean wasGround = y < ground;
					boolean solid = solidAt[y - lo];
					boolean onTop = solid && (y == hi || !solidAt[y - lo + 1]);
					at.set(x, y, z);
					if (solid && !wasGround) {
						chunk.setBlockState(at, !onTop ? fill : !smooth || y < floor ? topFill : layered(top, topFill, dens, y - lo, y < surface), 0);
					} else if (!solid && wasGround) {
						chunk.setBlockState(at, y < surface ? water : air, 0);
					} else if (!solid && under) {
						// Our trees and plants out of the way of its pieces.
						BlockState s = chunk.getBlockState(at);
						if (!s.isAir() && s.getFluidState().isEmpty()) {
							chunk.setBlockState(at, air, 0);
						}
					} else if (smooth && onTop && y < ground - 1) {
						// Cut down by the easing: the new top is the column's own top again, as a layer.
						chunk.setBlockState(at, layered(top, topFill, dens, y - lo, y < surface), 0);
					}
				}
			}
		}
	}

	/** Whether column (x, z) is within any of the boxes (whatever its height). */
	private static boolean inside(List<BoundingBox> boxes, int x, int z) {
		for (BoundingBox b : boxes) {
			if (b.minX() <= x && x <= b.maxX() && b.minZ() <= z && z <= b.maxZ()) {
				return true;
			}
		}
		return false;
	}

	/**
	 * The top of a column the easing moved: the column's own top layer (turf, soil, sand...) as many
	 * eighths high as the ground's line (where its density crosses nought, between this block and
	 * the next) is into the block; the whole block where the top isn't a smooth layer.
	 */
	private static BlockState layered(BlockState top, BlockState whole, float[] dens, int i, boolean wet) {
		if (!(top.getBlock() instanceof LayerBlock) || !SmoothGround.smooth(top)) {
			return whole;
		}
		float a = dens[i], b = i + 1 < dens.length ? dens[i + 1] : a - 1;
		int layers = Math.max(1, Math.min(LayerBlock.MAX_LAYERS, Math.round(8 * Math.min(1f, a / Math.max(1e-6f, a - b)))));
		return top.setValue(LayerBlock.LAYERS, layers).setValue(LayerBlock.WATERLOGGED, wet && layers < LayerBlock.MAX_LAYERS);
	}

	/** Block entity type ids by block. */
	private static final Map<Block, String> BLOCK_ENTITY_IDS = new ConcurrentHashMap<>();
	/**
	 * Block entities a structure never brings data for, whatever the library holds: command blocks
	 * run commands, spawners spawn, structure, jigsaw and test blocks are the game's own tools, an
	 * end gateway moves players. Their blocks get empty data. Builds made by people are checked
	 * before they go into the library (structures/builds.py); this is the last line.
	 */
	static final Set<String> REFUSED_BLOCK_ENTITIES = Set.of("minecraft:command_block", "minecraft:structure_block", "minecraft:jigsaw",
			"minecraft:mob_spawner", "minecraft:trial_spawner", "minecraft:test_block", "minecraft:test_instance_block", "minecraft:end_gateway");
	/** Entities a structure never spawns, whatever the library holds (nor any monster): they run commands, blow up, burn or spawn more. */
	static final Set<String> REFUSED_ENTITIES = Set.of("minecraft:command_block_minecart", "minecraft:tnt_minecart", "minecraft:spawner_minecart",
			"minecraft:tnt", "minecraft:end_crystal", "minecraft:wither", "minecraft:ender_dragon", "minecraft:lightning_bolt", "minecraft:falling_block",
			"minecraft:fireball", "minecraft:small_fireball", "minecraft:dragon_fireball", "minecraft:wither_skull", "minecraft:area_effect_cloud");

	/**
	 * Block entities for a chunk's structures' blocks: with the data the generator marked them
	 * with (a chest's loot table, a sign's words), or plain ones the game fills in when the chunk
	 * is finished (vanilla's own way, its "DUMMY" entries).
	 */
	private static void addBlockEntities(TerrainWorld w, ChunkAccess chunk, List<int[]> at) {
		ChunkPos pos = chunk.getPos();
		Map<Long, String> data = new HashMap<>();
		try {
			JsonObject m = JsonParser.parseString(w.marks(pos.x(), pos.z())).getAsJsonObject();
			for (JsonElement e : m.getAsJsonArray("be")) {
				JsonArray a = e.getAsJsonArray();
				data.put(BlockPos.asLong(a.get(0).getAsInt(), a.get(1).getAsInt(), a.get(2).getAsInt()), a.get(3).getAsString());
			}
		} catch (RuntimeException e) {
			LOGGER.warn("Couldn't read chunk {}'s structure marks", pos, e);
		}
		for (int[] b : at) {
			BlockPos p = new BlockPos(b[0], b[1], b[2]);
			BlockState state = w.state(b[3]);
			String snbt = data.get(p.asLong());
			CompoundTag tag = null;
			if (snbt != null) {
				String id = BLOCK_ENTITY_IDS.computeIfAbsent(state.getBlock(), block -> blockEntityId(state, p));
				if (!id.isEmpty() && !REFUSED_BLOCK_ENTITIES.contains(id)) {
					try {
						tag = TagParser.parseCompoundFully(snbt);
						tag.putString("id", id);
					} catch (CommandSyntaxException e) {
						LOGGER.warn("A structure's block entity data didn't read: {} ({})", snbt, e.getMessage());
					}
				}
			}
			if (tag == null) {
				tag = new CompoundTag();
				tag.putString("id", "DUMMY");
			}
			tag.putInt("x", b[0]);
			tag.putInt("y", b[1]);
			tag.putInt("z", b[2]);
			chunk.setBlockEntityNbt(tag);
		}
	}

	/** The id of the block entity a block makes ({@code minecraft:chest}), or empty if it makes none. */
	private static String blockEntityId(BlockState state, BlockPos p) {
		if (state.getBlock() instanceof EntityBlock eb) {
			BlockEntity be = eb.newBlockEntity(p, state);
			if (be != null) {
				Identifier id = BuiltInRegistries.BLOCK_ENTITY_TYPE.getKey(be.getType());
				if (id != null) {
					return id.toString();
				}
			}
		}
		return "";
	}

	/** A chunk's structures' entities (animals, boats, minecarts), spawned with its first animals. */
	private static void spawnStructureEntities(WorldGenRegion region, TerrainWorld w, ChunkPos pos) {
		JsonArray list;
		try {
			list = JsonParser.parseString(w.marks(pos.x(), pos.z())).getAsJsonObject().getAsJsonArray("entities");
		} catch (RuntimeException e) {
			LOGGER.warn("Couldn't read chunk {}'s structure entities", pos, e);
			return;
		}
		RandomSource random = RandomSource.create(((long) pos.x() << 32) ^ (pos.z() & 0xFFFFFFFFL));
		for (JsonElement e : list) {
			JsonArray a = e.getAsJsonArray();
			double x = a.get(0).getAsDouble(), y = a.get(1).getAsDouble(), z = a.get(2).getAsDouble();
			var type = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse(a.get(3).getAsString()));
			// Nothing a structure never spawns (REFUSED_ENTITIES), and no monster.
			if (type.isEmpty() || type.get().getCategory() == MobCategory.MONSTER
					|| REFUSED_ENTITIES.contains(String.valueOf(BuiltInRegistries.ENTITY_TYPE.getKey(type.get())))) {
				continue;
			}
			CompoundTag tag;
			try {
				String snbt = a.get(4).getAsString();
				tag = snbt.isEmpty() ? new CompoundTag() : TagParser.parseCompoundFully(snbt);
			} catch (CommandSyntaxException ex) {
				tag = new CompoundTag();
			}
			// Nothing rides along unchecked.
			tag.remove("Passengers");
			float yaw = random.nextFloat() * 360f;
			Entity ent = EntityType.loadEntityRecursive(type.get(), tag, region.getLevel(), EntitySpawnReason.STRUCTURE, en -> {
				en.snapTo(x, y, z, yaw, 0f);
				return en;
			});
			if (ent != null) {
				if (ent instanceof Mob mob) {
					mob.setPersistenceRequired();
				}
				region.addFreshEntityWithPassengers(ent);
			}
		}
	}

	/** The generator's index for air (its first state). */
	private static int blockAir() {
		return 0;
	}

	/** The steps other mods' features are placed in: their ores. */
	private static final Set<GenerationStep.Decoration> MOD_STEPS = EnumSet.of(GenerationStep.Decoration.UNDERGROUND_ORES);
	/** Whose features aren't placed: vanilla's (the generator lays its own ores) and ours. */
	private static final Set<String> NOT_MODS = Set.of("minecraft", TerrainTool.MOD_ID);

	/** By step, the places (as the game orders the world's features) of other mods' features to place; worked out on first use. */
	private volatile BitSet[] modFeatures;
	/** Other mods' features that failed once, not tried again. */
	private final Set<PlacedFeature> failed = ConcurrentHashMap.newKeySet();

	/**
	 * Vanilla's own decoration is left out (the generator plants its own trees and plants and lays
	 * its own ores). What is placed is as vanilla places it, step by step, each with its own seed:
	 * vanilla's structures' pieces, where the world has them, and other mods' ores, in the biomes
	 * they were added to.
	 */
	@Override
	public void applyBiomeDecoration(WorldGenLevel level, ChunkAccess chunk, StructureManager structures) {
		TerrainWorld w = TerrainWorld.current();
		boolean vanilla = w != null && w.vanilla.any() && structures.shouldGenerateStructures();
		BitSet[] mods = modFeatures(level);
		if (!vanilla && mods.length == 0) {
			return;
		}
		ChunkPos pos = chunk.getPos();
		SectionPos section = SectionPos.of(pos, level.getMinSectionY());
		BlockPos origin = section.origin();
		Registry<Structure> registry = level.registryAccess().lookupOrThrow(Registries.STRUCTURE);
		Map<Integer, List<Structure>> byStep = vanilla ? registry.stream().collect(Collectors.groupingBy(s -> s.step().ordinal())) : Map.of();
		WorldgenRandom random = new WorldgenRandom(new XoroshiroRandomSource(RandomSupport.generateUniqueSeed()));
		long seed = random.setDecorationSeed(level.getSeed(), origin.getX(), origin.getZ());
		int x0 = pos.getMinBlockX(), z0 = pos.getMinBlockZ();
		var heights = chunk.getHeightAccessorForGeneration();
		BoundingBox box = new BoundingBox(x0, heights.getMinY() + 1, z0, x0 + 15, heights.getMaxY(), z0 + 15);
		Set<Holder<Biome>> biomes = mods.length == 0 ? Set.of() : biomesAround(level, section);
		FeaturePlacer placer = new FeaturePlacer(level, this);
		for (int step = 0; step < GenerationStep.Decoration.values().length; step++) {
			int index = 0;
			for (Structure structure : byStep.getOrDefault(step, List.of())) {
				random.setFeatureSeed(seed, index, step);
				level.setCurrentlyGenerating(() -> registry.getResourceKey(structure).map(Object::toString).orElseGet(structure::toString));
				for (StructureStart start : structures.startsForStructure(section.x(), section.z(), structure)) {
					start.placeInChunk(level, structures, this, random, box, pos);
				}
				index++;
			}
			if (step < mods.length && !mods[step].isEmpty()) {
				long t0 = Profile.start();
				placeModFeatures(level, step, mods[step], biomes, placer, random, seed, origin);
				Profile.add(Profile.MOD_FEATURES, t0);
			}
		}
		level.setCurrentlyGenerating(null);
	}

	/**
	 * Other mods' features of a step that one of the biomes round a chunk has (vanilla's own way:
	 * each then checks the biome where it lands), in the game's order, each seeded by its place.
	 * One that fails is reported and skipped from then on, rather than stopping the world.
	 */
	private void placeModFeatures(WorldGenLevel level, int step, BitSet mods, Set<Holder<Biome>> biomes, FeaturePlacer placer, WorldgenRandom random,
			long seed, BlockPos origin) {
		FeatureSorter.StepFeatureData data = ((ChunkGeneratorAccess) this).terraintool$featuresPerStep().get().get(step);
		BitSet here = new BitSet();
		for (Holder<Biome> biome : biomes) {
			List<HolderSet<PlacedFeature>> features = biome.value().getGenerationSettings().features();
			if (step < features.size()) {
				for (Holder<PlacedFeature> f : features.get(step)) {
					int i = data.indexMapping().applyAsInt(f.value());
					if (i >= 0 && mods.get(i)) {
						here.set(i);
					}
				}
			}
		}
		Registry<PlacedFeature> registry = level.registryAccess().lookupOrThrow(Registries.PLACED_FEATURE);
		for (int i = here.nextSetBit(0); i >= 0; i = here.nextSetBit(i + 1)) {
			PlacedFeature feature = data.features().get(i);
			if (failed.contains(feature)) {
				continue;
			}
			random.setFeatureSeed(seed, i, step);
			level.setCurrentlyGenerating(() -> registry.getResourceKey(feature).map(Object::toString).orElseGet(feature::toString));
			try {
				placer.placeWithBiomeCheck(feature, random, origin);
			} catch (RuntimeException e) {
				if (failed.add(feature)) {
					LOGGER.warn("Another mod's feature {} failed in a world of continents and won't be placed again", registry.getKey(feature), e);
				}
			}
		}
	}

	/** The biomes of a chunk and those round it, as vanilla gathers them before placing features. */
	private Set<Holder<Biome>> biomesAround(WorldGenLevel level, SectionPos section) {
		Set<Holder<Biome>> biomes = new HashSet<>();
		ChunkPos.rangeClosed(section.chunk(), 1).forEach(p -> {
			for (LevelChunkSection s : level.getChunk(p.x(), p.z()).getSections()) {
				s.getBiomes().getAll(biomes::add);
			}
		});
		biomes.retainAll(biomeSource.possibleBiomes());
		return biomes;
	}

	/**
	 * By step, which of the world's features (by their place in the game's order) are other mods'
	 * to place, in the steps they're placed in; none at all (no mod has added any): empty. The
	 * first time, the log names them.
	 */
	private BitSet[] modFeatures(WorldGenLevel level) {
		BitSet[] m = modFeatures;
		if (m == null) {
			synchronized (this) {
				m = modFeatures;
				if (m == null) {
					modFeatures = m = findModFeatures(level);
				}
			}
		}
		return m;
	}

	/**
	 * Works out {@link #modFeatures}: every feature of the ore step that is neither vanilla's nor ours,
	 * named in the log.
	 */
	private BitSet[] findModFeatures(WorldGenLevel level) {
		Registry<PlacedFeature> registry = level.registryAccess().lookupOrThrow(Registries.PLACED_FEATURE);
		List<FeatureSorter.StepFeatureData> steps = ((ChunkGeneratorAccess) this).terraintool$featuresPerStep().get();
		GenerationStep.Decoration[] decoration = GenerationStep.Decoration.values();
		BitSet[] m = new BitSet[Math.min(steps.size(), decoration.length)];
		List<String> names = new ArrayList<>();
		for (int step = 0; step < m.length; step++) {
			m[step] = new BitSet();
			if (!MOD_STEPS.contains(decoration[step])) {
				continue;
			}
			List<PlacedFeature> features = steps.get(step).features();
			for (int i = 0; i < features.size(); i++) {
				Identifier id = registry.getKey(features.get(i));
				if (id != null && !NOT_MODS.contains(id.getNamespace())) {
					m[step].set(i);
					names.add(id.toString());
				}
			}
		}
		if (names.isEmpty()) {
			return new BitSet[0];
		}
		LOGGER.info("Other mods' ores in this world of continents: {}", String.join(", ", names));
		return m;
	}

	/**
	 * Vanilla's structures' starts, only in a world that has them (the world's own come as the chunk's
	 * blocks, and are no structures to the game).
	 */
	@Override
	public void createStructures(RegistryAccess access, ChunkGeneratorStructureState state, StructureManager structures, ChunkAccess chunk,
			StructureTemplateManager templates, ResourceKey<Level> level) {
		TerrainWorld w = TerrainWorld.current();
		if (w != null && w.vanilla.any()) {
			super.createStructures(access, state, structures, chunk, templates, level);
		}
	}

	/** As {@link #createStructures}: without vanilla's structures a chunk has none to refer to. */
	@Override
	public void createReferences(WorldGenLevel level, StructureManager structures, ChunkAccess chunk) {
		TerrainWorld w = TerrainWorld.current();
		if (w != null && w.vanilla.any()) {
			super.createReferences(level, structures, chunk);
		}
	}

	/**
	 * Where the game looks for a structure (maps, eyes of ender, the locate command): vanilla's
	 * search in a world that has vanilla's structures, else none (null) without searching.
	 */
	@Override
	public Pair<BlockPos, Holder<Structure>> findNearestMapStructure(ServerLevel level, HolderSet<Structure> structures, BlockPos pos, int radius,
			boolean skipKnown) {
		TerrainWorld w = TerrainWorld.current();
		return w != null && w.vanilla.any() ? super.findNearestMapStructure(level, structures, pos, radius, skipKnown) : null;
	}

	/** The continent's own animals where it has them, else vanilla's by biome. */
	@Override
	public WeightedList<MobSpawnSettings.SpawnerData> getMobsAt(Level level, StructureManager structures, MobCategory category, BlockPos pos) {
		TerrainWorld w = TerrainWorld.current();
		if (w != null) {
			var ours = w.fauna().at(category, pos);
			if (ours.isPresent()) {
				return ours.get();
			}
		}
		return super.getMobsAt(level, structures, category, pos);
	}

	/** Animals at generation, as vanilla's own generator spawns them, from the continent's own. */
	@Override
	public void spawnOriginalMobs(WorldGenRegion region) {
		ChunkPos pos = region.getCenter();
		TerrainWorld tw = TerrainWorld.current();
		if (tw != null) {
			spawnStructureEntities(region, tw, pos);
		}
		BlockPos at = pos.getWorldPosition().atY(region.getMaxY());
		WorldgenRandom random = new WorldgenRandom(new LegacyRandomSource(RandomSupport.generateUniqueSeed()));
		random.setDecorationSeed(region.getSeed(), pos.getMinBlockX(), pos.getMinBlockZ());
		TerrainWorld w = TerrainWorld.current();
		var ours = w == null ? java.util.Optional.<WeightedList<MobSpawnSettings.SpawnerData>>empty() : w.fauna().at(MobCategory.CREATURE, at);
		if (ours.isEmpty()) {
			NaturalSpawner.spawnMobsForChunkGeneration(region, at, pos, random);
		} else if (!ours.get().isEmpty()) {
			spawnCreatures(region, ours.get(), at, pos, random);
		}
	}

	/**
	 * Vanilla's {@code NaturalSpawner.spawnMobsForChunkGeneration} with a spawn list of our own:
	 * while a roll stays under the biome's chance, a group of one kind at a random spot, each a
	 * few blocks from the last, wherever the kind may stand.
	 */
	private static void spawnCreatures(ServerLevelAccessor level, WeightedList<MobSpawnSettings.SpawnerData> list, BlockPos at, ChunkPos chunk, RandomSource random) {
		if (!level.getLevel().getGameRules().get(net.minecraft.world.level.gamerules.GameRules.SPAWN_MOBS)) {
			return;
		}
		float chance = level.environmentAttributes().getValue(EnvironmentAttributes.CREATURE_WORLD_GEN_SPAWN_PROBABILITY, at);
		int x0 = chunk.getMinBlockX(), z0 = chunk.getMinBlockZ();
		TerrainWorld tw = TerrainWorld.current();
		while (random.nextFloat() < chance) {
			var picked = list.getRandom(random);
			if (picked.isEmpty()) {
				continue;
			}
			MobSpawnSettings.SpawnerData data = picked.get();
			EntityType<?> type = data.type();
			int count = data.count().sample(random);
			SpawnGroupData group = null;
			int x = x0 + random.nextInt(16), z = z0 + random.nextInt(16);
			int ox = x, oz = z;
			for (int i = 0; i < count; i++) {
				boolean placed = false;
				for (int tries = 0; !placed && tries < 4; tries++) {
					BlockPos p = topFreePos(level, type, x, z);
					// An animal its player added to a continent it isn't native to: any firm ground in daylight.
					boolean anywhere = tw != null && tw.fauna().anywhere(type, p);
					if (type.canSummon() && (anywhere ? firm(level, p) : SpawnPlacements.isSpawnPositionOk(type, level, p))) {
						float w = type.getWidth();
						double dx = Mth.clamp(x, x0 + w, x0 + 16.0 - w);
						double dz = Mth.clamp(z, z0 + w, z0 + 16.0 - w);
						if (level.noCollision(type.getSpawnAABB(dx, p.getY(), dz))
								&& (anywhere || SpawnPlacements.checkSpawnRules(type, level, EntitySpawnReason.CHUNK_GENERATION, BlockPos.containing(dx, p.getY(), dz), level.getRandom()))) {
							Entity e;
							try {
								e = type.create(level.getLevel(), EntitySpawnReason.NATURAL);
							} catch (Exception ex) {
								LOGGER.warn("Failed to create mob", ex);
								continue;
							}
							if (e == null) {
								continue;
							}
							e.snapTo(dx, p.getY(), dz, random.nextFloat() * 360.0F, 0.0F);
							if (e instanceof Mob mob && (anywhere || mob.checkSpawnRules(level, EntitySpawnReason.CHUNK_GENERATION)) && mob.checkSpawnObstruction(level)) {
								group = mob.finalizeSpawn(level, level.getCurrentDifficultyAt(mob.blockPosition()), EntitySpawnReason.CHUNK_GENERATION, group);
								level.addFreshEntityWithPassengers(mob);
								placed = true;
							}
						}
					}
					x += random.nextInt(5) - random.nextInt(5);
					z += random.nextInt(5) - random.nextInt(5);
					while (x < x0 || x >= x0 + 16 || z < z0 || z >= z0 + 16) {
						x = ox + random.nextInt(5) - random.nextInt(5);
						z = oz + random.nextInt(5) - random.nextInt(5);
					}
				}
			}
		}
	}

	/** Firm ground under a spot (not leaves, water or air), and daylight at it. */
	private static boolean firm(LevelReader level, BlockPos p) {
		BlockState below = level.getBlockState(p.below());
		return !below.isAir() && below.getFluidState().isEmpty() && !below.is(net.minecraft.tags.BlockTags.LEAVES) && level.getBlockState(p).getFluidState().isEmpty()
				&& level.getRawBrightness(p, 0) > 8;
	}

	/** The top of column (x, z) where a kind may stand, as vanilla's spawner finds it. */
	private static BlockPos topFreePos(LevelReader level, EntityType<?> type, int x, int z) {
		int y = level.getHeight(SpawnPlacements.getHeightmapType(type), x, z);
		return SpawnPlacements.getPlacementType(type).adjustSpawnPosition(level, new BlockPos(x, y, z));
	}

	/** The world's height in blocks, as its dimension type has it ({@code terraintool:overworld}). */
	@Override
	public int getGenDepth() {
		return 1088;
	}

	@Override
	public int getSeaLevel() {
		return SEA_LEVEL;
	}

	/** The world's lowest y, as its dimension type has it. */
	@Override
	public int getMinY() {
		return -64;
	}

	@Override
	public int getSpawnHeight(LevelHeightAccessor level) {
		return SEA_LEVEL + 1;
	}

	/**
	 * The y above column (x, z)'s ground, asked of the generator (no chunk is made); above its water
	 * instead, if it has any, for every heightmap but the ocean floor's.
	 */
	@Override
	public int getBaseHeight(int x, int z, Heightmap.Types type, LevelHeightAccessor level, RandomState random) {
		boolean wet = type != Heightmap.Types.OCEAN_FLOOR && type != Heightmap.Types.OCEAN_FLOOR_WG;
		return world(random, level).ground(x, z, wet);
	}

	/**
	 * Column (x, z)'s blocks from the world's bottom up, out of its whole chunk as the generator writes
	 * it (trees and all).
	 */
	@Override
	public NoiseColumn getBaseColumn(int x, int z, LevelHeightAccessor level, RandomState random) {
		TerrainWorld w = world(random, level);
		TerrainWorld.Chunk c = w.chunk(x >> 4, z >> 4);
		BlockState[] column = new BlockState[w.height];
		int i = ((z & 15) << 4) | (x & 15);
		for (int y = 0; y < w.height; y++) {
			column[y] = y + w.minY < c.top() ? w.state(c.state(y * 256 + i)) : Blocks.AIR.defaultBlockState();
		}
		return new NoiseColumn(w.minY, column);
	}

	/** The debug screen's line: the continent at the block (its name, cell and seed), or open sea. */
	@Override
	public void addDebugScreenInfo(List<String> info, RandomState random, BlockPos pos, SamplerContext context) {
		TerrainWorld w = TerrainWorld.current();
		if (w != null) {
			info.add("SRTG: " + w.describe(pos.getX(), pos.getZ()));
		}
	}
}
