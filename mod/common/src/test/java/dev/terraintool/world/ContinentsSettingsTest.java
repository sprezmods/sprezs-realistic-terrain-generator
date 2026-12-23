package dev.terraintool.world;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.serialization.JsonOps;
import org.junit.jupiter.api.Test;

/**
 * ContinentsSettings turns what a player chose on Customize into the world's definition, and
 * says what a definition means where it is silent. Both decide what every chunk of a world looks
 * like: a new world must say what new worlds have, and a world kept from an earlier version must
 * be read as that version made it, or its new chunks won't meet its old ones.
 */
class ContinentsSettingsTest {
	/** JSON written with ' for ", to be read in the tests. */
	private static JsonElement json(String text) {
		return JsonParser.parseString(text.replace('\'', '"'));
	}

	private static void assertJson(String want, String got) {
		assertEquals(json(want), JsonParser.parseString(got));
	}

	private static Optional<Double> none() {
		return Optional.empty();
	}

	/** Settings with nothing chosen but what the test sets. */
	private static final class Chosen {
		Optional<Double> scale = Optional.empty(), sea = Optional.empty();
		Map<String, Double> weights = Map.of(), structureRates = Map.of(), vanillaRates = Map.of();
		Optional<Boolean> structures = Optional.empty(), oneContinent = Optional.empty(), mixed = Optional.empty();
		Map<String, Map<String, Double>> plants = Map.of(), animals = Map.of();
		Optional<String> vanilla = Optional.empty(), spawn = Optional.empty(), terrain = Optional.empty();

		ContinentsSettings settings() {
			return new ContinentsSettings(scale, sea, weights, structures, structureRates, oneContinent, plants, animals, vanilla, vanillaRates, spawn, terrain, mixed);
		}

		String apply(String definition) {
			return settings().apply(definition.replace('\'', '"'));
		}
	}

	// A new world.

	@Test
	void aNewWorldSaysWhatNewWorldsHave() {
		assertJson("{'structures': {'enabled': true, 'rates': {}}, 'rules': {'heights_follow_scale': 1.0, 'coast_spacing': 1.0}, 'generation': 3, 'terrain': 'blocky'}",
				ContinentsSettings.forNewWorld("{}"));
	}

	@Test
	void aNewWorldKeepsWhatItsDefinitionSays() {
		String said = "{'structures': {'enabled': false}, 'rules': {'heights_follow_scale': 0.5, 'coast_spacing': 0.0, 'continent_scale': 2.0},"
				+ " 'generation': 0, 'terrain': 'smooth', 'recipes': [{'name': 'alps'}]}";
		assertJson(said, ContinentsSettings.forNewWorld(said.replace('\'', '"')));
	}

	@Test
	void aNewWorldOfVanillaBlocksKeepsHowItsTreesAreMade() {
		JsonObject made = JsonParser.parseString(ContinentsSettings.forNewWorld("{\"terrain\": \"vanilla\"}")).getAsJsonObject();
		assertEquals("leafy", made.get("vanilla_trees").getAsString());

		JsonObject said = JsonParser.parseString(ContinentsSettings.forNewWorld("{\"terrain\": \"vanilla\", \"vanilla_trees\": \"fences\"}")).getAsJsonObject();
		assertEquals("fences", said.get("vanilla_trees").getAsString());

		// Only those worlds: the others' trees aren't made of vanilla blocks.
		for (String terrain : new String[] { "smooth", "blocky" }) {
			JsonObject other = JsonParser.parseString(ContinentsSettings.forNewWorld("{\"terrain\": \"" + terrain + "\"}")).getAsJsonObject();
			assertFalse(other.has("vanilla_trees"), terrain);
		}
	}

	@Test
	void aNewWorldsVanillaStructuresAreFittedToTheLandUnlessSaidNot() {
		JsonObject fitted = JsonParser.parseString(ContinentsSettings.forNewWorld("{\"vanilla_structures\": {\"mode\": \"all\"}}")).getAsJsonObject();
		assertEquals(json("{'mode': 'all', 'fit': true, 'fit_smooth': true}"), fitted.get("vanilla_structures"));

		JsonObject said = JsonParser.parseString(ContinentsSettings.forNewWorld("{\"vanilla_structures\": {\"fit\": false, \"fit_smooth\": false}}")).getAsJsonObject();
		assertEquals(json("{'fit': false, 'fit_smooth': false}"), said.get("vanilla_structures"));

		// A world without vanilla's structures isn't given any.
		assertFalse(JsonParser.parseString(ContinentsSettings.forNewWorld("{}")).getAsJsonObject().has("vanilla_structures"));
	}

	// A world kept in a save.

	@Test
	void aKeptWorldThatSaysBothRulesIsLeftAsItIs() {
		String kept = "{\"rules\":{\"heights_follow_scale\":1.0,\"coast_spacing\":1.0},\"terrain\":\"blocky\"}";
		assertSame(kept, ContinentsSettings.asKept(kept));
	}

	@Test
	void aKeptWorldFromBeforeARuleCameIsReadAsItWasMade() {
		// Before 0.23 small continents' land wasn't lowered, before 0.25 continents were spaced by their squares.
		assertJson("{'rules': {'heights_follow_scale': 0.0, 'coast_spacing': 0.0}}", ContinentsSettings.asKept("{}"));
		assertJson("{'rules': {'heights_follow_scale': 1.0, 'coast_spacing': 0.0, 'ocean_km': 3.0}, 'recipes': []}",
				ContinentsSettings.asKept("{\"rules\": {\"heights_follow_scale\": 1.0, \"ocean_km\": 3.0}, \"recipes\": []}"));
	}

	@Test
	void aKeptWorldIsGivenNothingNewWorldsHave() {
		// No terrain (it stays smooth, as every world was), no generation, no structures.
		JsonObject kept = JsonParser.parseString(ContinentsSettings.asKept("{}")).getAsJsonObject();
		assertEquals(Set.of("rules"), kept.keySet());
	}

	// What the player chose.

	@Test
	void nothingChosenChangesNothing() {
		assertJson("{'recipes': [{'name': 'alps', 'weight': 1.0}], 'rules': {}}", new Chosen().apply("{'recipes': [{'name': 'alps', 'weight': 1.0}]}"));
	}

	@Test
	void theScaleTheSeaAndOneContinentGoIntoTheRules() {
		Chosen c = new Chosen();
		c.scale = Optional.of(0.5);
		c.sea = Optional.of(4.0);
		c.oneContinent = Optional.of(true);
		assertJson("{'rules': {'coast_spacing': 1.0, 'continent_scale': 0.5, 'ocean_km': 4.0, 'one_continent': 1.0}}", c.apply("{'rules': {'coast_spacing': 1.0, 'continent_scale': 1.0}}"));

		c = new Chosen();
		c.oneContinent = Optional.of(false);
		assertJson("{'rules': {'one_continent': 0.0}}", c.apply("{}"));
	}

	@Test
	void structuresAreTurnedOffOrGivenTheirRates() {
		Chosen off = new Chosen();
		off.structures = Optional.of(false);
		assertJson("{'rules': {}, 'structures': {'enabled': false, 'rates': {}}}", off.apply("{}"));

		// Rates alone leave them on, and are set over the definition's own.
		Chosen rates = new Chosen();
		rates.structureRates = Map.of("farmstead", 2.0, "lake_sauna", 0.0);
		assertJson("{'rules': {}, 'structures': {'enabled': true, 'rates': {'farmstead': 2.0, 'lake_sauna': 0.0, 'windmill': 3.0}}}",
				rates.apply("{'structures': {'enabled': false, 'rates': {'farmstead': 1.0, 'windmill': 3.0}}}"));
	}

	@Test
	void vanillasStructuresAreGivenTheirModeAndRates() {
		Chosen mode = new Chosen();
		mode.vanilla = Optional.of("all");
		assertJson("{'rules': {}, 'vanilla_structures': {'mode': 'all', 'rates': {}}}", mode.apply("{}"));

		// Rates alone are a choice of the player's own.
		Chosen rates = new Chosen();
		rates.vanillaRates = Map.of("minecraft:village", 0.5);
		assertJson("{'rules': {}, 'vanilla_structures': {'mode': 'custom', 'fit': false, 'rates': {'minecraft:village': 0.5}}}", rates.apply("{'vanilla_structures': {'fit': false}}"));
	}

	@Test
	void mixedBiomesGoIntoTheRulesAndANewWorldHasTheGenerationThatMakesThem() {
		Chosen c = new Chosen();
		c.mixed = Optional.of(true);
		assertJson("{'rules': {'one_continent': 0.0, 'mixed_biomes': 1.0}}", c.apply("{'rules': {'one_continent': 0.0, 'mixed_biomes': 0.0}}"));
		JsonObject made = JsonParser.parseString(ContinentsSettings.forNewWorld(c.apply("{}"))).getAsJsonObject();
		// Mixed biomes came with generation 2, and every generation after keeps them.
		assertTrue(made.get("generation").getAsInt() >= 2, "a new world of mixed biomes has a generation that makes them");

		c.mixed = Optional.of(false);
		assertJson("{'rules': {'mixed_biomes': 0.0}}", c.apply("{}"));
	}

	@Test
	void theStartContinentAndTheTerrainAreSaid() {
		Chosen c = new Chosen();
		c.spawn = Optional.of("alps");
		c.terrain = Optional.of("smooth");
		assertJson("{'rules': {}, 'spawn': 'alps', 'terrain': 'smooth'}", c.apply("{}"));
	}

	@Test
	void aContinentTypesShareIsSetByItsName() {
		Chosen c = new Chosen();
		c.weights = Map.of("alps", 0.0, "nowhere", 9.0);
		assertJson("{'rules': {}, 'recipes': [{'name': 'alps', 'weight': 0.0}, {'name': 'sahara', 'weight': 2.0}, {'weight': 1.0}]}",
				c.apply("{'recipes': [{'name': 'alps', 'weight': 1.0}, {'name': 'sahara', 'weight': 2.0}, {'weight': 1.0}]}"));
	}

	@Test
	void aContinentTypesPlantsAndAnimalsAreSetInEveryBiomeOfIt() {
		Chosen c = new Chosen();
		// (In an order that is kept, as the Customize screen's are.)
		Map<String, Double> plants = new LinkedHashMap<>(), animals = new LinkedHashMap<>();
		plants.put("fern", 0.5);
		plants.put("moss", 0.1);
		plants.put("reed", 0.0);
		animals.put("goat", 0.0);
		animals.put("ibex", 3.0);
		c.plants = Map.of("alps", plants);
		c.animals = Map.of("alps", animals);

		JsonObject made = JsonParser.parseString(c.apply("{'recipes': ["
				+ "{'name': 'alps',"
				+ " 'biome': {'landform': 'peaks', 'plants': [{'plant': 'fern', 'share': 0.2}], 'fauna': [{'animal': 'goat', 'weight': 5.0}]},"
				+ " 'regions': [{'biome': {'landform': 'valley'}}]},"
				+ "{'name': 'sahara', 'biome': {'landform': 'dunes', 'plants': [{'plant': 'fern', 'share': 0.2}]}}]}")).getAsJsonObject();
		JsonObject alps = made.getAsJsonArray("recipes").get(0).getAsJsonObject(), sahara = made.getAsJsonArray("recipes").get(1).getAsJsonObject();

		// One the biome has takes its new share or weight (0 too); one it hasn't is added, to grow
		// or spawn whatever the climate, unless its share or weight is 0.
		JsonObject peaks = alps.getAsJsonObject("biome");
		assertEquals(json("[{'plant': 'fern', 'share': 0.5}, {'plant': 'moss', 'share': 0.1, 'hardy': true}]"), peaks.get("plants"));
		assertEquals(json("[{'animal': 'goat', 'weight': 0.0}, {'animal': 'ibex', 'weight': 3.0, 'anywhere': true}]"), peaks.get("fauna"));

		// A region's biome too, and one written without the lists gets them.
		JsonObject valley = alps.getAsJsonArray("regions").get(0).getAsJsonObject().getAsJsonObject("biome");
		assertEquals(set("[{'plant': 'fern', 'share': 0.5, 'hardy': true}, {'plant': 'moss', 'share': 0.1, 'hardy': true}]"), set(valley.get("plants")));
		assertEquals(json("[{'animal': 'ibex', 'weight': 3.0, 'anywhere': true}]"), valley.get("fauna"));

		// Another continent type is left alone.
		assertEquals(json("{'name': 'sahara', 'biome': {'landform': 'dunes', 'plants': [{'plant': 'fern', 'share': 0.2}]}}"), sahara);
	}

	private static Set<JsonElement> set(String list) {
		return set(json(list));
	}

	private static Set<JsonElement> set(JsonElement list) {
		Set<JsonElement> set = new HashSet<>();
		list.getAsJsonArray().forEach(set::add);
		return set;
	}

	// Kept with the world.

	@Test
	void theChoicesAreKeptUnderTheseNames() {
		// They are in every customized world's level.dat: a name changed here would lose them.
		ContinentsSettings all = new ContinentsSettings(Optional.of(0.5), Optional.of(4.0), Map.of("alps", 2.0), Optional.of(false), Map.of("farmstead", 0.0), Optional.of(true),
				Map.of("alps", Map.of("fern", 0.5)), Map.of("alps", Map.of("ibex", 3.0)), Optional.of("custom"), Map.of("minecraft:village", 0.5), Optional.of("alps"), Optional.of("vanilla"),
				Optional.of(true));
		JsonElement kept = ContinentsSettings.CODEC.encodeStart(JsonOps.INSTANCE, all).result().orElseThrow();
		assertEquals(json("{'continent_scale': 0.5, 'ocean_km': 4.0, 'weights': {'alps': 2.0}, 'structures': false, 'structure_rates': {'farmstead': 0.0}, 'one_continent': true,"
				+ " 'plants': {'alps': {'fern': 0.5}}, 'animals': {'alps': {'ibex': 3.0}}, 'vanilla_structures': 'custom', 'vanilla_rates': {'minecraft:village': 0.5},"
				+ " 'spawn_continent': 'alps', 'terrain': 'vanilla', 'mixed_biomes': true}"), kept);
		assertEquals(all, ContinentsSettings.CODEC.parse(JsonOps.INSTANCE, kept).result().orElseThrow());
	}

	@Test
	void aWorldKeptWithNoChoicesHasNone() {
		// Worlds made before a choice came have nothing kept for it.
		ContinentsSettings read = ContinentsSettings.CODEC.parse(JsonOps.INSTANCE, json("{}")).result().orElseThrow();
		assertEquals(new ContinentsSettings(none(), none(), Map.of()), read);
		assertJson("{'rules': {}}", read.apply("{}"));
	}
}
