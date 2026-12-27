package dev.terraintool.world;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

/** What a world's definition says of vanilla's structures, as {@link VanillaStructures} reads it. */
class VanillaStructuresTest {
	@Test
	void theGroundIsFittedAsTheWorldsGenerationHasIt() {
		assertEquals(3, VanillaStructures.of("{\"generation\": 3, \"vanilla_structures\": {\"mode\": \"all\"}}").generation());
		// A world from before generations came doesn't say one, and keeps its ground as it was made.
		assertEquals(0, VanillaStructures.of("{\"vanilla_structures\": {\"mode\": \"all\"}}").generation());
	}

	@Test
	void aNewWorldHasTheNewestGeneration() {
		String made = ContinentsSettings.forNewWorld("{\"vanilla_structures\": {\"mode\": \"all\"}}");
		assertEquals(ContinentsSettings.GENERATION, VanillaStructures.of(made).generation());
	}
}
