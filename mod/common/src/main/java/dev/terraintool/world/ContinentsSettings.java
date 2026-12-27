package dev.terraintool.world;

import java.util.Map;
import java.util.Optional;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.serialization.Codec;
import com.mojang.serialization.codecs.RecordCodecBuilder;

/**
 * What a player chose for a new world of continents on the world creation screen's Customize:
 * the continent scale, the distance between continents (or one continent alone in the sea),
 * each continent type's share of the continents by name (0: none of it), the world's own
 * structures and vanilla's (each kind's rate), and per continent type the plants and animals it
 * has (by name: each plant's share of the ground cover, each animal's spawn weight; ones the
 * type hadn't are added, growing and spawning whatever their climate), and the type the world
 * starts on if the player chose one (else the spawn's is rolled like any), its terrain: smooth,
 * blocky (whole-block ground under the mod's trees and plants) or vanilla (blocks alone), and whether
 * its continents are of one biome each or mix in one or two other types (mixed). Kept with the world's
 * generator (in level.dat) and applied to the world's definition when the world is first opened;
 * from then on the definition kept in the save is the world's, so these change nothing later.
 */
public record ContinentsSettings(Optional<Double> continentScale, Optional<Double> oceanKm, Map<String, Double> weights, Optional<Boolean> structures,
		Map<String, Double> structureRates, Optional<Boolean> oneContinent, Map<String, Map<String, Double>> plants, Map<String, Map<String, Double>> animals,
		Optional<String> vanilla, Map<String, Double> vanillaRates, Optional<String> spawnContinent, Optional<String> terrain, Optional<Boolean> mixedBiomes) {
	/** Numbers by name or id: the shares, rates and weights the settings keep. */
	private static final Codec<Map<String, Double>> RATES = Codec.unboundedMap(Codec.STRING, Codec.DOUBLE);
	/** As level.dat keeps them, under the generator's {@code settings}: what wasn't chosen is left out. */
	public static final Codec<ContinentsSettings> CODEC = RecordCodecBuilder.create(i -> i.group(
			Codec.DOUBLE.optionalFieldOf("continent_scale").forGetter(ContinentsSettings::continentScale),
			Codec.DOUBLE.optionalFieldOf("ocean_km").forGetter(ContinentsSettings::oceanKm),
			RATES.optionalFieldOf("weights", Map.of()).forGetter(ContinentsSettings::weights),
			Codec.BOOL.optionalFieldOf("structures").forGetter(ContinentsSettings::structures),
			RATES.optionalFieldOf("structure_rates", Map.of()).forGetter(ContinentsSettings::structureRates),
			Codec.BOOL.optionalFieldOf("one_continent").forGetter(ContinentsSettings::oneContinent),
			Codec.unboundedMap(Codec.STRING, RATES).optionalFieldOf("plants", Map.of()).forGetter(ContinentsSettings::plants),
			Codec.unboundedMap(Codec.STRING, RATES).optionalFieldOf("animals", Map.of()).forGetter(ContinentsSettings::animals),
			Codec.STRING.optionalFieldOf("vanilla_structures").forGetter(ContinentsSettings::vanilla),
			RATES.optionalFieldOf("vanilla_rates", Map.of()).forGetter(ContinentsSettings::vanillaRates),
			Codec.STRING.optionalFieldOf("spawn_continent").forGetter(ContinentsSettings::spawnContinent),
			Codec.STRING.optionalFieldOf("terrain").forGetter(ContinentsSettings::terrain),
			Codec.BOOL.optionalFieldOf("mixed_biomes").forGetter(ContinentsSettings::mixedBiomes))
			.apply(i, ContinentsSettings::new));

	/** How new worlds of vanilla blocks make their trees' branches (the generator's {@code VanillaTrees}). */
	static final String VANILLA_TREES = "leafy";

	/**
	 * The newest generation this version makes, which new worlds get: what a world's generation has,
	 * by the mod version it came in (1 since 0.26: beaches, caves' biomes, ravines, flooded caves,
	 * springs, the deep dark's sculk; 2 since 1.0.1: Vanilla Only's trees without fences,
	 * continents of mixed biomes for worlds that ask for them, and the tuner's own tree species
	 * where its definition has them; 3: bare rock in the biome of the snow or the ground round it,
	 * so the weather doesn't change across a mountain,
	 * and plants kept over structures buried under them). A world of a newer one was made by a
	 * later version and isn't opened ({@link KeptDefinition}). The generator's own is
	 * {@code NEWEST_GENERATION} in crates/mc-export, which GeneratorTest checks this against.
	 */
	public static final int GENERATION = 3;

	/** Keeps its maps as unmodifiable copies (the maps within plants and animals as they are given). */
	public ContinentsSettings {
		weights = Map.copyOf(weights);
		structureRates = Map.copyOf(structureRates);
		plants = Map.copyOf(plants);
		animals = Map.copyOf(animals);
		vanillaRates = Map.copyOf(vanillaRates);
	}

	/** The scale, the distance between continents and the types' shares alone: nothing else chosen. */
	public ContinentsSettings(Optional<Double> continentScale, Optional<Double> oceanKm, Map<String, Double> weights) {
		this(continentScale, oceanKm, weights, Optional.empty(), Map.of(), Optional.empty(), Map.of(), Map.of(), Optional.empty(), Map.of(), Optional.empty(), Optional.empty(),
				Optional.empty());
	}

	/**
	 * A new world's definition with what new worlds have where it doesn't say: structures (on,
	 * every kind at its rules' rate), small continents' lower land (heights_follow_scale 1),
	 * continents spaced by their coasts (coast_spacing 1) and vanilla's structures, if it has them,
	 * fitted to the land and kept clear of by its own (fit), written out so the definition kept in
	 * the save says so.
	 */
	public static String forNewWorld(String json) {
		JsonObject def = JsonParser.parseString(json).getAsJsonObject();
		if (!(def.get("structures") instanceof JsonObject)) {
			JsonObject s = new JsonObject();
			s.addProperty("enabled", true);
			s.add("rates", new JsonObject());
			def.add("structures", s);
		}
		JsonObject rules = def.get("rules") instanceof JsonObject r ? r : new JsonObject();
		if (!rules.has("heights_follow_scale")) {
			rules.addProperty("heights_follow_scale", 1.0);
		}
		if (!rules.has("coast_spacing")) {
			rules.addProperty("coast_spacing", 1.0);
		}
		def.add("rules", rules);
		// What the generation has: the newest this version makes.
		if (!def.has("generation")) {
			def.addProperty("generation", GENERATION);
		}
		// Vanilla's structures, if it has them, fitted to the land (and ours clear of them).
		if (def.get("vanilla_structures") instanceof JsonObject v && !v.has("fit")) {
			v.addProperty("fit", true);
		}
		// And after 0.27.0 the eased ground topped with smooth layers, filled up to houses' floors.
		if (def.get("vanilla_structures") instanceof JsonObject v && !v.has("fit_smooth")) {
			v.addProperty("fit_smooth", true);
		}
		// The terrain, Blocky unless chosen (since 1.0.1; Customize writes the choice,
		// Smooth included). Worlds kept from before say nothing and stay Smooth.
		if (!def.has("terrain")) {
			def.addProperty("terrain", "blocky");
		}
		// A world of vanilla blocks keeps the way its trees are made, so a later default never
		// changes the trees of its chunks to come.
		if (def.get("terrain") instanceof com.google.gson.JsonPrimitive t && t.isString() && t.getAsString().equals("vanilla") && !def.has("vanilla_trees")) {
			def.addProperty("vanilla_trees", VANILLA_TREES);
		}
		return def.toString();
	}

	/**
	 * A world's definition as kept in its save: one that doesn't say its {@code terrain} is smooth, as
	 * every world was before the choice came (0.28), so it needs nothing added for it.
	 * One made before mod 0.23 doesn't say whether
	 * small continents' land is lowered, and wasn't (heights_follow_scale 0); one made before
	 * 0.25 doesn't say whether its continents are spaced by their coasts, and weren't
	 * (coast_spacing 0: by their squares). So its chunks to come match those made.
	 */
	public static String asKept(String json) {
		JsonObject def = JsonParser.parseString(json).getAsJsonObject();
		JsonObject rules = def.get("rules") instanceof JsonObject r ? r : new JsonObject();
		if (rules.has("heights_follow_scale") && rules.has("coast_spacing")) {
			return json;
		}
		if (!rules.has("heights_follow_scale")) {
			rules.addProperty("heights_follow_scale", 0.0);
		}
		if (!rules.has("coast_spacing")) {
			rules.addProperty("coast_spacing", 0.0);
		}
		def.add("rules", rules);
		return def.toString();
	}

	/** A world definition (JSON) with these settings in it. */
	public String apply(String json) {
		JsonObject def = JsonParser.parseString(json).getAsJsonObject();
		JsonObject rules = def.get("rules") instanceof JsonObject r ? r : new JsonObject();
		continentScale.ifPresent(v -> rules.addProperty("continent_scale", v));
		oceanKm.ifPresent(v -> rules.addProperty("ocean_km", v));
		oneContinent.ifPresent(v -> rules.addProperty("one_continent", v ? 1.0 : 0.0));
		// Mixed continents need the generation that brought them, which new worlds have
		// (forNewWorld); one of an older generation keeps one biome per continent.
		mixedBiomes.ifPresent(v -> rules.addProperty("mixed_biomes", v ? 1.0 : 0.0));
		def.add("rules", rules);
		if (structures.isPresent() || !structureRates.isEmpty()) {
			JsonObject s = def.get("structures") instanceof JsonObject o ? o : new JsonObject();
			s.addProperty("enabled", structures.orElse(true));
			JsonObject rates = s.get("rates") instanceof JsonObject r ? r : new JsonObject();
			structureRates.forEach(rates::addProperty);
			s.add("rates", rates);
			def.add("structures", s);
		}
		if (vanilla.isPresent() || !vanillaRates.isEmpty()) {
			JsonObject v = def.get("vanilla_structures") instanceof JsonObject o ? o : new JsonObject();
			v.addProperty("mode", vanilla.orElse("custom"));
			JsonObject rates = v.get("rates") instanceof JsonObject r ? r : new JsonObject();
			vanillaRates.forEach(rates::addProperty);
			v.add("rates", rates);
			def.add("vanilla_structures", v);
		}
		spawnContinent.ifPresent(v -> def.addProperty("spawn", v));
		// Always said when chosen, smooth too: a new world that doesn't say is Blocky (forNewWorld),
		// a kept one Smooth (asKept).
		terrain.ifPresent(t -> def.addProperty("terrain", t));
		if (def.get("recipes") != null && def.get("recipes").isJsonArray()) {
			for (JsonElement e : def.getAsJsonArray("recipes")) {
				if (e instanceof JsonObject recipe && recipe.get("name") != null) {
					String name = recipe.get("name").getAsString();
					Double w = weights.get(name);
					if (w != null) {
						recipe.addProperty("weight", w);
					}
					Map<String, Double> p = plants.get(name), a = animals.get(name);
					if (p != null || a != null) {
						tune(recipe, p, a);
					}
				}
			}
		}
		return def.toString();
	}

	/**
	 * A continent type's plants and animals as chosen: every biome of its recipe (its own and
	 * its regions') gets each plant's share and each animal's weight; one it hadn't is added,
	 * marked to grow (hardy) or spawn (anywhere) whatever the climate.
	 */
	private static void tune(JsonElement e, Map<String, Double> plants, Map<String, Double> animals) {
		if (e instanceof JsonObject o) {
			// A biome (one written before it had plants or animals gets the list).
			if (o.has("landform") || o.get("plants") instanceof JsonArray && o.get("fauna") instanceof JsonArray) {
				if (plants != null) {
					set(list(o, "plants"), "plant", "share", "hardy", plants);
				}
				if (animals != null) {
					set(list(o, "fauna"), "animal", "weight", "anywhere", animals);
				}
			}
			for (Map.Entry<String, JsonElement> m : o.entrySet()) {
				tune(m.getValue(), plants, animals);
			}
		} else if (e instanceof JsonArray a) {
			for (JsonElement x : a) {
				tune(x, plants, animals);
			}
		}
	}

	/** The list an object has under a key, given an empty one if it has none. */
	private static JsonArray list(JsonObject o, String key) {
		if (o.get(key) instanceof JsonArray a) {
			return a;
		}
		JsonArray made = new JsonArray();
		o.add(key, made);
		return made;
	}

	/**
	 * Gives each named entry of a list (its name under {@code idKey}) its value under {@code valueKey};
	 * one the list hadn't is added with {@code newKey} set true, unless its value is 0.
	 */
	private static void set(JsonArray list, String idKey, String valueKey, String newKey, Map<String, Double> values) {
		values.forEach((id, value) -> {
			for (JsonElement x : list) {
				if (x instanceof JsonObject c && c.get(idKey) != null && c.get(idKey).getAsString().equals(id)) {
					c.addProperty(valueKey, value);
					return;
				}
			}
			if (value > 0) {
				JsonObject c = new JsonObject();
				c.addProperty(idKey, id);
				c.addProperty(valueKey, value);
				c.addProperty(newKey, true);
				list.add(c);
			}
		});
	}
}
