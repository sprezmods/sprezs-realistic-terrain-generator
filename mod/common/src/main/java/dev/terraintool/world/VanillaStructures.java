package dev.terraintool.world;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.terraintool.mixin.SpreadingPlacementAccess;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderLookup;
import net.minecraft.world.level.levelgen.structure.StructureSet;
import net.minecraft.world.level.levelgen.structure.placement.ConcentricRingsStructurePlacement;
import net.minecraft.world.level.levelgen.structure.placement.RandomSpreadStructurePlacement;
import net.minecraft.world.level.levelgen.structure.placement.StructurePlacement;

/**
 * Vanilla's structures in a world of continents, as its definition has them
 * ({@code vanilla_structures}: mode {@code off}, {@code on} or {@code custom}, and in custom each
 * structure set's rate by id, 1 as vanilla has it, 0 none). Off by default: the world's own
 * structures stand in for them. On, they come in the vanilla biomes the continents' columns
 * have (villages on plains, savanna, taiga, snow and desert; temples in deserts and jungles;
 * igloos on snow; monuments in the deep sea between continents). In worlds from mod 0.26
 * ({@code fit}) the ground is eased to their pieces as vanilla's own terrain is, and the world's
 * own structures keep clear of where vanilla's villages and outposts may stand; in worlds made
 * before, they stand on the ground as it is. In worlds made after 0.27.0 ({@code fit_smooth}) the
 * ground that easing raised or cut is topped with the column's own smooth layer, and filled right
 * up to the floors of villages' and outposts' houses (see ContinentsChunkGenerator.adaptToStructures).
 * {@code generation} is the world's own ({@link ContinentsSettings#GENERATION}), 0 where its definition
 * doesn't say: how the ground is fitted has changed with it.
 */
public record VanillaStructures(String mode, Map<String, Double> rates, boolean fit, boolean smooth, int generation) {
	/** None of vanilla's structures: what a definition that doesn't say (or can't be read) comes to. */
	public static final VanillaStructures OFF = new VanillaStructures("off", Map.of(), false, false, 0);

	/** The sets the world creation screen offers, with what they are (others, a mod's, are listed by id). */
	public static final List<String[]> KNOWN = List.of(
			new String[] { "minecraft:villages", "Villages", "Plains, desert, savanna, snowy and taiga villages, with their villagers" },
			new String[] { "minecraft:pillager_outposts", "Pillager outposts", "Watchtowers of pillagers near villages' biomes" },
			new String[] { "minecraft:desert_pyramids", "Desert pyramids", "Temples in the desert, with their trapped treasure room" },
			new String[] { "minecraft:jungle_temples", "Jungle temples", "Mossy temples in the jungle, with their traps" },
			new String[] { "minecraft:swamp_huts", "Witch huts", "Huts on stilts in swamps, with a witch and her cat" },
			new String[] { "minecraft:igloos", "Igloos", "Igloos on snowy plains, some with a basement" },
			new String[] { "minecraft:woodland_mansions", "Woodland mansions", "Huge mansions of illagers in dark forests" },
			new String[] { "minecraft:ocean_monuments", "Ocean monuments", "Guardians' temples in the deep sea" },
			new String[] { "minecraft:ocean_ruins", "Ocean ruins", "Ruins of stone and sandstone on the sea floor" },
			new String[] { "minecraft:shipwrecks", "Shipwrecks", "Wrecks on the sea floor, with their chests and maps" },
			new String[] { "minecraft:buried_treasures", "Buried treasure", "Chests buried on beaches (where a map leads)" },
			new String[] { "minecraft:mineshafts", "Mineshafts", "Abandoned mineshafts under the ground, with their rails and cave spiders" },
			new String[] { "minecraft:strongholds", "Strongholds", "The strongholds with the End portal, found with eyes of ender" },
			new String[] { "minecraft:ruined_portals", "Ruined portals", "Broken Nether portals, with a chest" },
			new String[] { "minecraft:trail_ruins", "Trail ruins", "Buried ruins to dig up with a brush" },
			new String[] { "minecraft:trial_chambers", "Trial chambers", "Copper and tuff vaults under the ground, with their spawners and keys" },
			new String[] { "minecraft:ancient_cities", "Ancient cities", "Deep dark cities of the warden" },
			new String[] { "minecraft:abandoned_camp", "Abandoned camps", "Camps left behind, with their chests" });

	/** The world's choice, from its definition (none said: off). */
	public static VanillaStructures of(String definition) {
		try {
			JsonObject def = JsonParser.parseString(definition).getAsJsonObject();
			if (!(def.get("vanilla_structures") instanceof JsonObject v)) {
				return OFF;
			}
			String mode = v.get("mode") != null ? v.get("mode").getAsString() : "off";
			Map<String, Double> rates = new HashMap<>();
			if (v.get("rates") instanceof JsonObject r) {
				for (Map.Entry<String, JsonElement> e : r.entrySet()) {
					rates.put(e.getKey(), e.getValue().getAsDouble());
				}
			}
			return new VanillaStructures(mode, Map.copyOf(rates), v.get("fit") != null && v.get("fit").getAsBoolean(),
					v.get("fit_smooth") != null && v.get("fit_smooth").getAsBoolean(),
					def.get("generation") != null ? def.get("generation").getAsInt() : 0);
		} catch (RuntimeException e) {
			return OFF;
		}
	}

	/** Whether the world has vanilla's structures at all (its mode isn't off). */
	public boolean any() {
		return !mode.equals("off");
	}

	/** A set's rate: 0 none, 1 as vanilla has it. */
	public double rate(String id) {
		return switch (mode) {
			case "off" -> 0;
			case "on" -> 1;
			default -> rates.getOrDefault(id, 1.0);
		};
	}

	/** The structure sets the world places: those it has, each at its rate. */
	public Stream<Holder<StructureSet>> sets(HolderLookup<StructureSet> all) {
		return all.listElements().flatMap(h -> {
			double r = rate(h.key().identifier().toString());
			if (r <= 0) {
				return Stream.empty();
			}
			if (Math.abs(r - 1) < 1e-6) {
				return Stream.of((Holder<StructureSet>) h);
			}
			StructureSet s = h.value();
			return Stream.of(Holder.direct(new StructureSet(s.structures(), scaled(s.placement(), r))));
		});
	}

	/**
	 * A placement at a rate: fewer starts kept (its frequency lowered) below 1, a denser grid
	 * (spacing and separation shrunk by the square root) above; strongholds, more or fewer of them.
	 */
	static StructurePlacement scaled(StructurePlacement p, double r) {
		if (p instanceof RandomSpreadStructurePlacement rs) {
			SpreadingPlacementAccess a = (SpreadingPlacementAccess) rs;
			float frequency = a.terraintool$frequency();
			int spacing = rs.spacing(), separation = rs.separation();
			if (r < 1) {
				frequency = (float) (frequency * r);
			} else {
				double k = Math.sqrt(r);
				spacing = Math.max(2, (int) Math.round(spacing / k));
				separation = Math.max(0, Math.min(spacing - 1, (int) Math.round(separation / k)));
			}
			return new RandomSpreadStructurePlacement(rs.locateOffset(), a.terraintool$reduction(), frequency, a.terraintool$salt(), a.terraintool$exclusion(),
					spacing, separation, rs.spreadType());
		}
		if (p instanceof ConcentricRingsStructurePlacement cr) {
			SpreadingPlacementAccess a = (SpreadingPlacementAccess) cr;
			int count = Math.max(1, (int) Math.round(cr.count() * r));
			return new ConcentricRingsStructurePlacement(cr.locateOffset(), a.terraintool$reduction(), a.terraintool$frequency(), a.terraintool$salt(),
					a.terraintool$exclusion(), cr.distance(), cr.spread(), count, cr.preferredBiomes());
		}
		return p;
	}
}
