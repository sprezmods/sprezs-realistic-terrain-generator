# Architecture

How Sprez's Realistic Terrain Generator (SRTG), Sprez's Far View and the tuner work, and why they
are built the way they are. It is written for a human or agent who can program and has never seen
this code. The doc comments in the code go into more detail, and where this document and the code
disagree, the code is right.

* [How it works](#how-it-works)
* [The parts](#the-parts)
* [A world must stay the same forever](#a-world-must-stay-the-same-forever)
* [The world of continents](#the-world-of-continents)
* [Building a continent](#building-a-continent)
* [From a continent to columns](#from-a-continent-to-columns)
* [Plants and animals](#plants-and-animals)
* [From columns to blocks](#from-columns-to-blocks)
* [The generator library](#the-generator-library)
* [The mod](#the-mod)
* [Far View](#far-view)
* [The tuner](#the-tuner)
* [Performance](#performance)
* [References](#references)

## How it works

### A world of islands

An SRTG world is an ocean with continents in it. Each continent is modelled on a real place: the
White Mountains of New England, the lakes of Finland, the redwood coast of California, the Florida
Keys, and dozens more.

```mermaid
flowchart LR
    seed["Your seed and<br/>world settings"] --> map["A map of continents,<br/>each from a real place"]
    map --> shape["Each continent shaped<br/>by uplift, rivers and ice"]
    shape --> life["Plants, animals, caves<br/>and buildings added"]
    life --> blocks["Minecraft blocks,<br/>made as you explore"]
```

Minecraft makes a world a small square at a time (a chunk), whenever a player comes near, and in any
order. Rivers make that hard. Where a river runs depends on the whole valley it drains, which can be
hundreds of chunks across. With sea all round every continent, each one can be worked out on its
own, rivers and all, and any chunk of it can then be made whenever the game asks.

### Shaping a continent

A continent is shaped the way real land is, in a second or two instead of millions of years.

```mermaid
flowchart LR
    lift["Land lifted up<br/>into mountains"] --> wear["Rain and rivers<br/>wear it down"]
    wear --> ice["Glaciers carve<br/>the cold valleys"]
    ice --> water["Lakes fill, and every<br/>river finds the sea"]
```

The land is pushed up into hills and mountains. Rain and rivers then wear it down: rivers cut
valleys, and the bigger a river, the deeper it cuts. Where the climate is cold, glaciers carve the
high valleys wide. Water fills the hollows to make lakes, and every river is followed down to the
sea. Because the valleys were carved by the water in them, rivers always run downhill, every lake
has a shore, and the water joins up the way it does in real land.

### Plants, animals and buildings

Each place has a climate: how warm it is, how wet, and how that changes with height. The climate
decides what grows. Every tree species and ground plant has the conditions it needs, so a forest
thins out up a mountain and gives way to heather and bare rock. Soil lies deep in the valleys and
thin on steep slopes. The animals are those native to the real place.

Underground there are caves and ores, and the rocks are the ones the place has. On the surface stand
buildings of the place: a Mediterranean village, a research station on the ice, an abandoned mine in
the hills.

### Into Minecraft

The world is made by a separate program, the generator, written in the Rust language for speed. The
mod loads it into the game. When Minecraft needs new land, the mod asks the generator for it, and
the generator turns its continents into Minecraft blocks. It works out 16 by 16 chunks at a time, so
a tree or a building that crosses from one chunk into the next comes out whole.

SRTG worlds are much taller than vanilla ones: the highest peaks stand about 700 blocks above the
sea.

### Your world never changes under you

Minecraft only makes land when a player comes near it, so a world made today is still making new
land a year from now. If an update changed how land is made, the new land wouldn't line up with the
old, and you'd find a cliff through the middle of your continent.

```mermaid
flowchart TD
    update["A new version of SRTG"]
    update --> fresh["New worlds get the<br/>newest continents"]
    update --> kept["Your world keeps the<br/>recipe it was made with"]
    kept --> match["New land you find still<br/>lines up with the old"]
```

So each world keeps its own recipe in its save, every continent included, and new versions of SRTG
keep making land the old way for worlds made by older ones. Every change to the code is tested
against worlds made by earlier versions.

### Seeing far

Far View is a second mod that draws the land far past Minecraft's view distance, out to the horizon.
Making real chunks that far out would take far too long, so it asks the generator for a lighter version of
the land (its shape, its colours, and the trees on it) and draws that beyond the real blocks. It
works in ordinary Minecraft worlds too, and with shader packs.

### Where the continents are tuned

The continents were shaped in the tuner, a desktop app made for it. It shows a continent in 3D and
changes it as you move sliders: how tall the mountains are, how far apart the valleys, how much it
rains. It runs the same generator as the game, so what it shows is what you get in Minecraft.

## The parts

SRTG adds a world type to Minecraft: continents in an ocean, each modelled on a real place. The
generator is a Rust library, and the mod is the Java that puts what it makes into the game.

```
biomes/ trees/ plants/ fauna/     data, compiled into the crates
crates/terrain-core               continents, regions, rivers, columns, trees and plants
crates/mc-export                  columns to blocks: soil, caves, ores, structures; writes saves
crates/mc-native                  an open world as chunks, behind a C interface
mod/common                        the mod, which calls mc-native from Java
mod/fabric, mod/neoforge          its two loaders
farview/                          Far View, a second mod: draws land past the render distance
tuner/                            a desktop app that calls terrain-core and mc-export directly
```

`terrain-core` works in metres, climate and rock, and has no Minecraft code in it, though its data
names some blocks and mobs by id. `mc-export` decides which block each material becomes. `mc-native`
holds an open world (`Gen`), keeps what is slow to make and exports about two dozen C functions. The
tuner calls the same code, never a copy of it, so what it shows is what the game makes.

```mermaid
flowchart LR
    data["biomes/ trees/ plants/ fauna/<br/>the data, as JSON"]
    templates["structures/<br/>building templates"]
    core["terrain-core<br/>continents, rivers, columns, trees"]
    export["mc-export<br/>columns to Minecraft blocks"]
    native["mc-native<br/>the generator library"]
    tuner["the tuner<br/>a desktop app"]
    srtg["SRTG<br/>mod/"]
    farview["Far View<br/>farview/"]
    dh["Distant Horizons<br/>if installed"]
    game(("Minecraft"))

    data --> core
    templates -->|library.bin| export
    core --> export --> native
    core --> tuner
    export --> tuner
    native -->|C functions| srtg
    srtg -->|chunks| game
    srtg -->|its continents, through Far View's API| farview
    srtg -->|its continents, through Distant Horizons' API| dh
    farview -->|the land past the render distance| game
```

Neither mod needs the other. Far View defines an interface (`FarSource`) for whoever knows what the
distant land looks like, SRTG implements it, and in a vanilla world Far View uses its own
implementation.

The data folders are compiled into the library. A biome, a tree species, a plant or an animal is an
entry in a JSON file, and most new ones need no code. (A new biome's file is also named in
`presets.rs`, and an animal of SRTG's own needs its looks made in the mod.)

| Folder | What it holds | Read by |
|---|---|---|
| `biomes/` | one blueprint per biome: its landform, climate, rock, water, forest, plants, animals and, for most, the continent it starts on | `terrain-core/src/presets.rs` |
| `trees/species.json` | tree species | `terrain-core/src/flora/mod.rs` |
| `plants/plants.json` | ground plants and the habitats they need | `terrain-core/src/flora/ground.rs` |
| `fauna/` | animals, and the bodies of SRTG's own | `terrain-core/src/fauna.rs`, the mod |
| `structures/` | Python that builds the library of building templates | `mc-export/src/structures/` (embedded as `library.bin`) |
| `builds/` | buildings made by people in the game, saved by structure blocks, in place of templates | `structures/builds.py`, into `library.bin` |

A chunk is made in these steps. From [The world of continents](#the-world-of-continents) on, the
sections below follow them in order.

```mermaid
flowchart TD
    def["the world's definition<br/>kept in the save"]
    layout["lay out the continents<br/>one to a cell, each rolled from a recipe"]
    build["build a continent<br/>its regions simulated, then its water"]
    columns["columns<br/>height, surface, soil, water"]
    tile["plan a tile of 16 × 16 chunks<br/>structures, trees, plants"]
    chunk["a chunk's blocks<br/>rock, ores and caves filled in"]
    java["ContinentsChunkGenerator<br/>sets the game's blocks"]

    def --> layout --> build --> columns --> tile --> chunk --> java
```

## A world must stay the same forever

The same seed and the same world definition give the same blocks, on every platform, in whatever
order chunks are asked for, in every later version. A save holds the chunks a player has visited,
made by whatever version they had then. A chunk made today has to meet those without a seam: a cliff
where a hill was, or half a tree, can't be repaired afterwards. This rule limits what any change to
the generator may do, and several parts of the design exist only to keep it.

### Determinism

* Everything in the generator is a pure function of the settings, the seed and a position. Random
  choices are hashes of a seed and some coordinates (`noise.rs`: `hash`, `hash01`, `Simplex`), or
  come from a random generator seeded by one for a single tree or structure, so nothing depends on
  what was made before. Objects wider than a column, such as a rock tower, an iceberg or a tree,
  stand on hashed grids, so a column only has to look at the few grid cells whose objects could
  reach it.
* Work is shared between threads by column, row or region, each writing its own part of the result.
  There are no parallel floating-point sums, whose result depends on how the work was split.
* A `HashMap` may be looked up in but its iteration order may not reach the result: it differs from
  one map to the next, even within a run.
* The terrain passes take most of their powers, sines and exponentials from the `libm` crate. The
  standard library's come from the platform's own C library and can differ in the last bit. Some of
  the code (mostly tree growth, village layout and ore veins) uses the standard ones. New code
  should use `libm`, and the checks run on both Windows and Linux.

### The definition kept in the save

A seed is not enough to describe a world, because the continents it is rolled from keep being tuned.
So when a world is made the mod writes its whole definition, every continent's recipe included, to
`terraintool/world.json` in the save, and reads it from there ever after
(`TerrainWorld.definition`). Retuning a blueprint in `biomes/` changes new worlds only.

A definition goes through three functions of `ContinentsSettings`:

* `apply` writes in what the player chose on the Customize screen.
* `forNewWorld` writes out everything a new world has that the definition doesn't mention:
  structures, `generation`, the terrain, and so on. A default that is only in the code would change
  for old worlds too when the code changes, so defaults for new worlds are spelled out in the save.
* `asKept` fills in what a kept definition doesn't say with what was true before the setting
  existed: a world that doesn't mention `heights_follow_scale` or `coast_spacing` has both at 0.

```mermaid
flowchart LR
    customize["the Customize screen"] -->|apply| made["a new world"]
    made -->|forNewWorld: every default written out| kept[("terraintool/world.json<br/>in the save")]
    kept -->|asKept: what it doesn't say read as it was| opened["the world opened again"]
    opened --> gen["the generator"]
    opened -.->|can't be read, or a later version made it| refused["not opened"]
```

The generator's own reading of a missing field is the oldest behaviour as well: no structures,
`generation` 0, smooth terrain (`WorldDef` in `mc-native/src/lib.rs`).

If the kept definition can't be read, the world is not opened (`KeptDefinition`). Opening it with
the built-in definition would look fine and make every new chunk from the wrong world. Nor is a world
whose `generation` is newer than this version makes: a later version made it, and this one would
make its chunks still to come differently.

### The generation switch

A change to the generator that isn't a setting hangs on the definition's `generation` number
(`PlanOptions::generation`, `Kind::since`, `Template::since`, the ores' `since`). A world whose definition has
generation 0 keeps generating without what came with 1: beaches, underground biomes, ravines, caves
flooded by the sea, springs, sculk in the deep dark, ores that go with a kind of rock, and large ore
veins. Generation 2 came with 1.0.1: trees without fences in worlds of vanilla blocks
(`VanillaTrees::in_generation`), continents of mixed biomes for worlds that ask for them ([Mixed
biomes](#mixed-biomes)), and the tuner's own tree species for worlds whose definition has them
(`species`, `SPECIES_GENERATION`); otherwise a world of generation 2 generates as one of generation 1.
Generation 3 puts bare rock in the biome of what is round it: the snow's above the snowline
(`Area::above_snowline`), the ground's below. Cold rock was `stony_peaks` before, where the game has it
rain far up a mountain, so the weather flipped between rain and snow wherever rock lay among other
ground (`RockBiome`, `biome_for`). New worlds get 3. A further change that would alter existing
worlds needs a new number, and the code that came before has to stay. The newest is `NEWEST_GENERATION` (`mc-export`) and
`ContinentsSettings.GENERATION`. A world of a newer one, made by a later version, isn't opened. A
new generation adds its new worlds to `tests/golden/frozen/`.

What the definition does not hold is the library: `trees/species.json`, `plants/plants.json`, the
structure templates and the rules in the code. Definitions name species, plants and animals by id,
so adding one touches no existing world, but changing a species' shape changes that tree in all of
them. The one exception is the species a player made or changed in the tuner's tree lab, which Use
in Minecraft writes into the definition (`species`), so the world keeps them as they were sent. A new kind of structure would take up room on continents already begun, so it has to come with
a generation (`Kind::since`). So does a build made by a person in place of a template: it is used
from its generation on (`Template::since`), and older worlds keep the template.

### The golden tests

`crates/mc-native/tests/golden.rs` builds whole worlds and digests their chunks by block and biome
name (ground, caves, ores, plants, trees, structures with their block entities and entities), with
the spawn, the structures nearby and the far-view data. Worlds are of two kinds. Frozen worlds
(`tests/golden/frozen/`: this version's new worlds, the forms older versions saved, one continent
of each type) and the libraries every world shares (tree species, plants, saplings, structure
templates) are recorded in `tests/golden/frozen.txt`, and never change. What only a later
generation uses, such as a species' vanilla trees as generation 2 makes them, is a fact of its
own. New worlds made from the built-in continents are recorded in `tests/golden/new-worlds.txt`,
and are recorded again when content is added (`SRTG_RECORD_NEW_WORLDS=1`). It also makes one
world again and asks for the chunks backwards, which catches anything that depends on order. The
test's header says what to do when a fingerprint moves. `GeneratorTest` opens the frozen definitions
from Java, through `asKept`, and must get the same.

`terrain-core` has golden tests of its own (`tests/determinism.rs`, `tests/blueprints.rs`), and
tests that an area cut into pieces equals the same area made whole.

## The world of continents

`world.rs` lays the world out. A river can't be worked out without its whole drainage basin, so a
world with land everywhere could only be generated in pieces if every piece knew about the rest.
Here every continent is surrounded by sea, every basin is inside one continent, and a continent can
be simulated alone and still be right.

### Recipes

A continent is rolled from a recipe (`recipe.rs`): a biome, the rules for the continent's size and
coast, and a range for any setting that may vary. `ContinentRecipe::roll` draws each ranged setting
from a hash of the continent's seed and the setting's name, so giving another setting a range
doesn't change what the first one rolls. A rolled continent is one biome over one region. The
simulation below handles many regions, which the tuner can make continents of and a world of mixed
biomes uses.

### Laying them out

`World` puts candidates on a grid laid like bricks, one per cell. Each cell's recipe (by the
recipes' weights) and seed are hashes of the world's seed and the cell, so any part of the world can
be laid out alone, in any order. Cell (0, 0), the spawn, always stands. Two rules place the rest,
chosen by `WorldRules::coast_spacing`:

* By their coasts, which new worlds use: the distance the player asked for is the sea between
  neighbouring coasts. Cells are gathered into groups and each group's continents are pulled in
  toward the group's centre until their coast is that far from the nearest one. `spacing.rs` gives a
  continent's land cheaply, from the same noise its build starts with, so nothing is simulated to
  place it. Groups are packed in four turns so that no two neighbours are packed at once, which
  keeps the result independent of the order it is asked for.
* By their squares, kept for worlds whose definition says `coast_spacing` 0: the distance is between
  the squares the continents are built in. Land fills only part of a square, so a short distance
  between squares can still be a kilometre of sea. That is why the first rule exists.

Spaced by their coasts, squares overlap, so a tile of chunks can hold columns of several continents.
Each column belongs to the continent whose land is nearest, and the two sea floors are eased into
each other over 48 blocks either side of the line (`Gen::plan_rect`).

### Scale, spawn and one continent

`continent_scale` multiplies a continent's size after it is rolled. Below 0.85, the scale the
recipes are tuned at, the heights shrink too, by the square root of the ratio
(`WorldRules::height_factor`). Without that, small continents would be up to twice as steep and all
mountain. The lapse rate (how fast the air cools with height) rises by the same factor, so a small
Himalaya still has snow on its peaks.

`one_continent` leaves only the spawn's. `Gen::spawn` builds the spawn continent and takes the dry
land nearest its focus, a place on its largest river away from the coast.

### Mixed biomes

With `mixed_biomes` (Customize's *Biomes: Mixed*), each continent is still its cell's recipe, which
decides its size, coast and where it stands, so the layout is the same as without. One or two of
the world's other recipes are mixed in (`World::partners`): drawn by their weights from hashes of
the world's seed and the cell, without repeats, so a cell's partners never depend on what was laid
out first. In a world of one continent, where the weights only choose that continent, any of the
others may be drawn, alike. A recipe whose landform is shaped from the whole coast (keys, a
lagoon: `Landform::whole_continent`) is never mixed in, and nothing is mixed into one, because as
one region among others it would flatten or ring only part of a coast. A continent too small to
give each biome about two regions a kilometre across gets fewer partners, the smallest none.

The continent's settings (`World::settings`) then have no regions and a palette of its own biome
and its partners', each rolled from its recipe with the continent's seed, so the build lays the
regions out afresh (`layout::roll`) by the biomes' placement rules and nothing else. Its own
biome's frequency is multiplied by the number of partners, so it takes about half the land.
Regions are `mixed_region_km` across: about two to each biome, at most 3 km (room for a region's
relief and valleys inside the 600 m band where it gives way to its neighbours) and at least 1 km.
Plants, trees, animals, caves and the game's biomes all follow the region a column is in, as on any
continent of several regions.

Mixed continents came with generation 2 (`MIXED_GENERATION`). `Gen::new` reads a definition of an
older generation as one biome per continent whatever it says, since the versions that made it
didn't know the setting.

## Building a continent

`Continent::build_with` in `continent.rs` simulates a continent on a grid of cells, normally 32
blocks wide, in a second or two. Everything finer is worked out later, per column. Its phases:

1. Land (`layout::land`): which cells are land, from warped noise.
2. Layout (`layout.rs`): the regions, each with a site, a weight and its own copy of a biome. A
   point belongs to the region whose site is nearest after its weight is taken into account, with
   the point moved by a gentle warp so that borders wander.
3. Lowland (`layout::lowland`): the level the regions sit in. It rises gently inland, and along
   borders it falls all the way to the sea.
4. Regions (`region.rs`): each region simulated alone, in parallel.
5. Assembly: the regions put together over the lowland, easing down to it near borders.
6. Fjords: ground carved below sea level that the open sea reaches becomes sea.
7. Long lakes (`lakes::river_lakes`): dug along the main rivers where the biome asks for them.
8. Hydrology: hollows filled to lakes, rims raised, rain routed downhill.
9. Ice (`glacier.rs`), then the river network, fitted to the ground the hydrology left.
10. The fields columns read: slope, distance to the coast, and so on.

### Why regions are simulated alone

In a region's simulation, every cell that isn't its own (sea or a neighbour) is held at the lowland
and acts as an outlet. The region drains to its edges like an island, and reads nothing outside
itself except the shared plan. So a region's result depends only on its own biome and shape, editing
one never re-simulates another, and the result can be cached under exactly what it reads
(`RegionCache`). Since the lowland drains along every border, water leaving a region always reaches
the sea. The cost is that two regions always meet in a low valley.

A region's simulation starts from an uplift pattern, wears it down with the stream power law (a
river cuts faster the more water it carries and the steeper it runs) and hillslope creep, scales the
result so its highest ground is the biome's relief, shapes it with ice, and dams lakes in its
valleys. Relief and valley spacing together set steepness: the mean slope comes out near relief
divided by half the valley spacing. Grid routing alone would carve long parallel valleys on even
slopes, so the erosion's flow directions are jittered by a hash.

### The order of the water

Rivers and lakes are worked out for the whole continent, never for a region or a chunk, so water
always connects. The order of the last phases follows from what each of them reads:

* The long lakes are dug before the hydrology runs, and nothing marks them as lakes. They are
  hollows in the ground. The hydrology fills every hollow to its spill level, so the dug ones get
  their level, rim and outflow by the same rules as natural ones, and the rivers are routed through
  them. They can't be dug in the regions' simulations, where the dam lakes are made, because the
  large rivers run along the lowlands between regions.
* The rims are the last change to the ground. The routing, the ice and the rivers read the ground as
  it is then, so nothing has to be corrected afterwards.

### The rules water keeps

* A river's surface only goes downhill, and it follows the ground. Where a straight surface would
  sag above the valley floor, the segment is split (`river_courses`).
* Rivers only cut. The bed and the banks are never higher than the ground was, so carving can't
  build a levee (`carve_river`).
* Every lake has a rim of cells a block above its water. Near lakes the ground is interpolated twice
  (`ground_at`): once as it is, for the bed, and once with the lake's cells raised to just under the
  water, which decides where the water ends. Interpolating the true ground alone would sag below the
  water just outside the rim, pulled down by the deep cells beside it.
* A column beside water is at least as high as that water, or the water would pour out when the game
  updates it. `finish` raises it if need be, but that is a safety net: if it happens often, lakes
  stand behind walls. `AreaStats::held_fraction` counts it, and tests keep it and `lifted_fraction`
  (levees) near zero.
* Fine detail fades out near water, because the water's level was worked out from the ground without
  it.
* A river ends at the shore, and none crosses to another continent.

## From a continent to columns

`area.rs` makes block columns: a height, a surface material, the depth of soil, and water if there
is any. A column is a function of the continent, the settings, its own position and its four
neighbours, so areas cut any way line up. `generate_area` makes every column of a rectangle;
`generate_area_strided` makes one column per patch of `stride` blocks, for views from far away.

### `sample`, then `finish`

`Ctx::sample` makes one column by itself. It looks up the simulated ground, with the position warped
so that valleys and rivers lose the grid's straightness, and then runs steps that each work on the
ground the last one left:

1. Fine detail: gullies, roughness, cliff bands on hard rock, sea cliffs, drifts of sand.
2. Landforms: rock formations, plateaus and gorges, dunes, outcrops, bog, chalk cliffs, keys, the
   lagoon. The ones that shape a coast come last, because they work from the height the others
   reached.
3. Water and ice: the river's channel, the lake, the bog pool, the glacier, the sea.

The order is part of the result: swapping two steps changes worlds. Gullies come from tiles of a
second erosion pass at 8 blocks a cell (`detail.rs`). Each tile keeps only the small-scale part of
what it eroded and overlaps its neighbours, so the tiles don't seam.

`finish` runs once a column's neighbours are known. It works out the slope, picks the material (an
ordered list of rules, `material_before_snow` and `material_below_snowline`), sets how much soil
lies under it, and rounds the height to a whole block, or to an eighth of a block on soil gentle
enough for a layer. The thresholds in the rules are shifted by noise so that boundaries wander
instead of following contour lines.

### Biomes are recipes

A `Biome` (`params.rs`) is a set of physical inputs (relief, valley spacing, rock hardness, mean
temperature, rain, wind), the engine constants it was tuned with, its water rules, one landform with
that landform's settings, its forest, plants, caves and animals, and where a layout may put it. The
`params!` macro declares each number with its range, unit and hint, which is also what builds the
tuner's sliders, so a new parameter is one entry there.

Near a border every biome value is the mix of the regions' values by weight, with two exceptions. A
sand sea keeps its own rules right up to its border (`sand_sea`), because blending it made a ragged
margin. Sand laid by wind is worked out for each region with its own wind and the results blended,
because blending the wind's direction turns the dune pattern, and far from the origin a small turn
moves a crest many blocks.

`Biome::sim_key` is the part of a biome the simulation reads, and `continent_key` the part of the
settings. Everything else shapes only columns, so it can change without rebuilding the continent. A
new field that the simulation reads has to be in the key, or caches will return the wrong land.

### Landforms

`Landform` is what a biome adds on top of the simulated ranges: canyon formations, dunes, savanna
outcrops, peat bog, chalk coast, fjords, keys, a lagoon, or a plateau cut by gorges. Fjords are
carved inside the region's simulation. The rest are made per column (`canyon.rs`, `landforms.rs`,
`plateau.rs`, and `area.rs` for keys and lagoons), because a rock spire a few blocks across is far
below the simulation's grid. A discrete object only stands where its centre is at least half its own
landform, so none is cut off by a border.

### Units and scale

Parameters are in metres or blocks, never in grid cells, and `meters_per_block` converts. The
built-in continents use one metre per block. The world is 1088 blocks tall, from Y -64, so that the
highest mountains fit without being squashed: compressing only the vertical flattens every slope.

## Plants and animals

### Trees

A species (`trees/species.json`) is a form, a bark, a foliage and a shape in real units: height,
trunk thickness, where the crown starts and how wide it is, the temperatures it grows between, and
so on. `flora/grow.rs` grows one from that. A broadleaf grows by space colonisation: points fill the
crown's outline, each pulls the nearest branch tip toward it and is used up when a branch arrives.
The branching looks natural because every twig competes for room. A conifer is a straight trunk with
whorls of branches. Branches get their thickness from the twigs they carry.

Growing a tree takes milliseconds, and a forest has thousands, so each species keeps a library: 8
variants of each size, grown once for forests and once for open ground, and only when first needed.
Planting (`flora::plant`) tries the points of a jittered grid. At each it decides by hash whether a
tree stands, from the biome's cover, its clearings, the slope, the soil and the temperature, and
then picks a species, a variant, a quarter turn, a mirror and a shade of foliage.

A crown reaches up to 24 blocks from its trunk (`MAX_REACH`). Whoever wants every tree in a square
has to generate the ground 24 blocks further on every side, which `mc_export::tile_margin` does.

### Ground plants

A plant (`plants/plants.json`) is a block and a habitat: the light, moisture, temperatures and soils
it wants. `flora/ground.rs` reads the habitat off each column: light from the foliage above it,
moisture from the rain, the water table, nearby water, the soil and whether it lies in a hollow. A
plant is picked by its share in the biome times how well the spot suits it, in patches. A spot that
suits none of them stays bare.

### Animals

Each biome lists the animals native to it (`Biome::fauna`), by the ids in `fauna/fauna.json`:
vanilla mobs standing in for real ones, and SRTG's own. The mod spawns animals from that list
instead of vanilla's list for the game's biome (`world/Fauna.java`). Monsters, bats and glow squid
stay vanilla's. [FAUNA.md](FAUNA.md) lists them by continent.

SRTG's own animals are drawn on one of vanilla's bodies, on the deer's (`DeerModel.java`) or on a
body of their own (`fauna/bodies.json`). `mod/tools/fauna_textures.py` paints their textures. For
the ones on vanilla's bodies it needs to know where each part lies in the texture, which it gets
from your copy of the game: run `./gradlew :common:bodyShapes` in `mod/` first. The coats of those
are in `mod/tools/fauna_coats.py`.

## From columns to blocks

`mc-export` turns an area of columns into chunks. The mod's library and the tuner's "Export to
Minecraft", which saves an area as a playable world, both go through it, so an exported world and a
generated one are alike.

### One column

`plan_column` takes a column's material and gives the blocks it is made of: the surface block, the
soil under it, the rock under that, and the stone or deepslate at the bottom whatever the surface
is. It also picks the game's biome from the temperature, the rain, the material and the water. The
biome doesn't shape the land. It sets what the game reads from it (colours, weather, mobs, where
vanilla's structures may stand) and where emeralds and extra gold may lie.

Heights are in eighths of a block, and an eighth is a layer block: `terraintool:grass_layer`, sand,
gravel and so on (`Layer` in `blocks.rs`), or vanilla's snow. A column that ends on a whole block
ends on a full layer too, so that the mod can draw all of the ground as one smooth surface.

### Three terrains

A world's `terrain` decides how those heights come out (`Partials`, `PlanOptions::vanilla`):

* Smooth: layer blocks, and the mod's trees and plants. Worlds that don't say are this.
* Blocky: every height rounded up to a whole block, under the same trees and plants. New worlds are
  this unless the player picks another.
* Vanilla: whole blocks, trees of vanilla logs and leaves (`flora/vanilla.rs`, from the same
  skeletons), and a vanilla plant standing in for each of the mod's (the `vanilla` field of
  `plants.json`). The trunk and limbs half a block or thicker are logs, and thinner branches in the
  crown are leaves (the definition's `vanilla_trees`, `leafy` in new worlds). A thin branch with no
  leaves near it is a fence in worlds of generation 0 and 1. From generation 2 it turns to leaves
  too if it leads on to leaves, and is left off if it doesn't, like a dead branch's stub.

### Planning a tile

A `Tile` is a square of chunks planned together: what each column is made of, and the blocks
standing on it. The mod plans 16 × 16 chunks at a time, because the margin a tile needs (see
`MAX_REACH`) would cost far more around single chunks. `plan_tile_with` runs these phases in order:

1. Structures level and clear their ground, and mark columns where no tree, plant or cave may go.
2. Trees are chosen, on the levelled ground.
3. Fallen logs are laid among them, and bed into the ground.
4. Needles turn the ground under conifers to podzol.
5. The columns take their blocks from the ground as it now is, and learn how high caves may reach.
6. The blocks of the trees, the logs, the plants and the moss on walls are placed in turn. Each
   gives way to what is there already.
7. The structures' blocks go over everything.

A chunk is written from its tile by `Tile::chunk_states`, which fills in the rock, the ores and the
caves as it goes.

### Caves

Caves (`caves.rs`) are carved where noise fields say, so a cave runs on across chunks without any
chunk knowing about another. Keeping them clear of water is the difficult part: water beside an open
cave pours into it. So each column is given a ceiling for its caves when its tile is planned
(`cave_tops`): a few blocks under dry ground, more under water and near it, and through the surface
only on bare rock and steep turf away from water and trees, which is where cave mouths open. Near
the sea, caves below sea level are full of water up to it, with a band of solid rock between them
and the dry ones. A biome's `CaveRules` add karst, lava tubes, ice caves or lush caves.

### Ores

Ores (`ores.rs`) are vanilla's blobs, with the bands meant for mountains stretched over taller ones.
A blob can cross a chunk's edge, so each chunk works out the blobs of its eight neighbours as well
as its own, each blob seeded by its chunk and its number. Both chunks then get the same blob
whichever is made first.

### Structures

Buildings are templates made in Python (`structures/`) and packed into
`crates/mc-export/src/structures/library.bin`, which is compiled in. Edit the Python and run
`structures/library.py`; never edit the packed file.

A continent's structures are planned once, when it is built (`structures/plan.rs`,
`plan_continent`). For each kind the continent may have, its rules say how many there should be, the
continent's grid is scored for sites, and the best that fit are taken. A single building is fitted
to the ground near its site; a village is laid out street by street on the ground as it is
(`village.rs`). On a continent of several biomes a kind stands only in the regions it belongs to
(`kind_regions`: those of the biomes its list names, or anywhere for a kind of any continent, less
the biomes it excludes), with its numbers from their share of the land and coast. A continent of
one biome plans as it always has. The plan is plain data in the continent's own coordinates
(`Site`), and each tile takes what touches it. [STRUCTURES.md](STRUCTURES.md) lists the kinds.

A template can also be built by a person in the game and saved with structure blocks (`builds/`,
read by `structures/builds.py`; [BUILDING.md](BUILDING.md)). It is packed beside the template it
replaces, with the generation it is used from, and planning asks each kind as the world's generation
has it (`Kind::in_generation`), so older worlds plan with the templates they always had.

## The generator library

`mc-native` is what the mod loads. `Gen` is an open world: the layout, the definition's choices and
three caches, of continents, of continents the far view needs, and of tiles. A slot in a cache is
filled by the first thread that asks and the others wait for that slot only. The caches never change
a result, only the time it takes. The far view has its own because it looks at dozens of continents,
and would push out the ones that chunks are being made from.

`ffi.rs` is the C interface. Every function catches panics, returns an error value and leaves the
message for `tt_last_error`, so a bug in the generator is an error in the game's log and not a
crash. `API_VERSION` goes up when a function's signature or meaning changes, and the mod refuses a
library with another. `jni.rs` has the same functions for older Minecraft versions
([PORTS.md](PORTS.md)), whose Java has no finished foreign function API. Nothing on this branch
calls it.

Chunks cross into Java as numbers. `State` in `mc-export`'s `blocks.rs` numbers every block state
the generator can place. Java asks the library for each number's name (`minecraft:stone`,
`terraintool:oak_branch[...]`) and keeps the game's block for it, so the numbers never reach a save.
The golden test digests chunks by these names, so renumbering changes no fingerprint.

For land seen from afar, `Gen::lod` gives the ground at any spacing straight from the column
function, without planning tiles, and `Gen::trees` the trees as simple shapes. At a block a column
`lod` gives what the chunks will hold, trees and buildings included, because that is where the far
land meets the game's own.

## The mod

`mod/common` is the mod, written against Minecraft alone. `mod/fabric` and `mod/neoforge` each
compile common's sources with their own entry points and make a jar. Common never imports a loader's
classes: what it needs from one goes through `Platform`, and the loader's events come in through
`Events` and `ClientEvents`. The largest difference is how block models are wrapped, so
`GroundQuads` works out what happens to each face and a small class per loader applies it.

The mod's id is `terraintool` and its Java package `dev.terraintool`, which are older than its name.
Saves hold the id in every block, entity and dimension of the mod, so it can't change, and nor can
the ids of the mod's blocks, items and animals. `mod/ids.txt` lists every id a release has had, and
`tools/port_test.py` fails if the game lacks one of them.

Folders named `src/dev` hold tools for development (screenshots, scripted walks, timing). They run
in the dev clients and are in no jar, so nothing in `src/main` can refer to them except by name. In
the client's mixin configuration and Far View's, `defaultRequire` is 0: a mixin that no longer fits
the game, Sodium or Iris is skipped, where failing would stop the game. Far View's mixins into Iris
and Sodium have a configuration of their own (`sprezfarview.compat.mixins.json`) that isn't
required, so one that can't be applied at all (its method's arguments changed, say) is left out
too, and `IrisFarHooks` (`IrisFarHooks12` for Iris 1.12) turns the far view's shader-pack drawing
off if Iris lacks a method it calls. Nothing reports a skipped mixin, so check such a change in the
game.

### From the generator to a chunk

The world type is a world preset (`data/terraintool/worldgen/world_preset/`) whose overworld uses
`ContinentsChunkGenerator`, `ContinentsBiomeSource` and a taller dimension type. The nether and the
end are vanilla's.

`TerrainWorld` is the open world on the Java side. It reads or writes the definition, opens the
library and turns the generator's numbers into block states. The library comes out of the jar into
`.terraintool/natives` in the game's folder, under a name made from its contents, because a loaded
library is locked and an update must not collide with it.

For a chunk the game calls `createBiomes`, then `buildTerrain`. Rust writes the chunk's state
numbers into a buffer outside Java's heap, one buffer per thread, and Java sets the blocks. Trees,
plants and SRTG's own structures are already in them. What vanilla would do next is left out, with
two exceptions in `applyBiomeDecoration`: the pieces of vanilla's structures, in worlds that have
them, and ores added by other mods, which are placed as vanilla would place them.

Other threads may still be asking the generator for something when a world closes, so `TerrainWorld`
counts the calls under way and frees the world only after the last one returns.

### Worlds it won't open

An SRTG world isn't made or opened when the generator can't run on the computer (the jar has no
library for it, or it doesn't load), nor when the definition kept in its save can't be read or a
later version made it. In
singleplayer `ClientWorldGuard` shows why; a server writes it to its log and stops
(`TerrainWorld.serverStarting`). Both come before anything is generated, so the save isn't touched.

### Customize

`CustomizeContinentsScreen` and its pages change a `ContinentChoices`: the continents' size and
spacing, which types the world has, its terrain and whether its continents mix biomes. The result
is a `ContinentsSettings`, which is stored with the world's chunk generator in `level.dat` and
applied to the definition the first time the world opens. From then on only the kept definition
matters. The map on the screen comes from a world of its own opened in the generator on another
thread (`ContinentPreviews`), from the definition the new world will have, so it shows the
continents the new world will have.

### The mod's blocks

* Layer blocks (`LayerBlock`): ground in eighths of a block. With whole blocks only, gentle slopes
  are wide terraces. Vanilla's snow layers work this way, but a player sinks into snow and only snow
  has them.
* Branches, foliage and fallen logs (`BranchBlock`, `FoliageBlock`, `FallenLogBlock`): vanilla logs
  are a block thick, which a grown tree's limbs are not. Branches are 2 to 14 pixels thick and can
  run diagonally.
* Plants that vanilla doesn't have, and saplings. A sapling grows into a tree from
  `resources/tree_library`, grown ahead of time by the `tree_library` example of `mc-export`.

Layers on their own would still show a step every eighth of a block, so loose ground is drawn as one
sloped surface (`SmoothGround`, `GroundQuads`): each corner of a layer is the mean height of the
columns around it. It is walked on as it is drawn, which is why so many mixins deal with movement.
Vanilla's stepping, pathfinding, jumping and shape code all assume blocks with flat tops
(`EntityMixin`, `WalkNodeEvaluatorMixin`, `MoveControlMixin`, `BlockStateBaseMixin`). Plants and
other small things standing on a layer are lowered onto its surface (`Grounding`). Under an Iris
shader pack each of the mod's blocks takes the ID of the vanilla block it stands in for, so that the
pack lights and sways it the same way (`ShaderBlockIds`).

In a world with blocky or vanilla terrain nothing is smooth. The server tells each player as they
join (`BlockyTerrain`), because if the client and the server disagreed about how high the snow is,
the server would correct every step. A server without SRTG says nothing, so a client joining
another's server takes the ground as blocky until it is told otherwise.

Most block resources (models, loot tables, tags, names) are written by `mod/tools/gen-resources.mjs`
from lists that have to match `ModBlocks.java` and the lists in the Rust crates. The textures are
drawn by `gen-textures.mjs` (plants and trees) and `fauna_textures.py` (animals and spawn eggs).
Each generator lists what it wrote in `mod/tools/written/`, and takes out only files of its own
list. A file in `art/`, made by a person, is never written over: the build ships it in place of the
generator's ([ART.md](ART.md)). `mod/tools/check_generated.py` runs every generator and compares
what comes out with what's committed, as the automated checks do.

```mermaid
flowchart LR
    lists["lists in the tools,<br/>and the data folders"] --> gens["the generators in mod/tools"]
    gens --> resources["mod/common/src/main/resources<br/>models, loot, names, textures"]
    art["art/<br/>made by people"] --> jars["the jars"]
    resources --> jars
    gens -.->|never write a file art/ has| art
```

### Vanilla's structures

They are off unless the player turns them on, since SRTG's own stand in for them. A world that has
them gets vanilla's placement, scaled by each kind's rate (`VanillaStructures`). Vanilla's generator
eases its terrain to fit a village, so `ContinentsChunkGenerator.adaptToStructures` does the same to
SRTG's ground. SRTG's own structures keep clear of every place a village or an outpost might stand
(`mc-native/src/vanilla.rs`, which repeats vanilla's placement arithmetic).

### Distant Horizons

With Distant Horizons installed, `compat/DistantLod` answers it straight from the generator, so it
draws land without every chunk of it being made first. It works out a few sections at a time, on
Distant Horizons' own threads, and lets a thread go rather than hold it waiting. On the client,
`compat/DistantFoliage` darkens the far crowns: Distant Horizons colours a tree by its leaf
texture's average, which makes far forests lime green. Both use only Distant Horizons' API, and the
mod is compiled against that API alone.

## Far View

`farview/` is a mod of its own (id `sprezfarview`), laid out as `mod/` is, with its own jars. It
draws the overworld past the game's chunks, in singleplayer or on a server that streams it. It stays
off when Distant Horizons or Voxy is installed, since both would draw the same land.

```mermaid
flowchart LR
    subgraph sources["where the land comes from"]
        continents["SRTG's continents"]
        vanilla["a vanilla world's own noise"]
        server["a server that streams it"]
    end
    edited["chunks players changed, laid over it"]
    threads["Far View's own threads<br/>sample tiles, build meshes"]
    drawn["drawn past the game's chunks<br/>blocks near, a surface to the horizon, trees"]
    pack["or drawn by a shader pack's<br/>programs for far terrain"]

    sources --> edited --> threads --> drawn
    threads --> pack
```

### Where the land comes from

A `FarSource` gives the land as columns at any spacing, and the trees as points with a size, without
making chunks. `FarSources` picks one for a world:

* A mod that makes worlds can offer its own by naming a `FarSourceProvider` to its loader (an
  entrypoint on Fabric, a service on NeoForge). SRTG's is `ContinentsFarSource`.
* In a world that uses vanilla's noise, `VanillaSource` reads the noise itself: the game's density
  function down each far column until it meets ground, then the game's own surface rules for what
  the ground is made of. Trees and structures exist only in finished chunks, so trees are invented
  by biome (`VanillaTrees`). Players can turn this off.

Over the source goes `EditedSource`: chunks that players have changed, drawn as they stand.
`EditedChunks` finds them by comparing a chunk with what the source says, as it unloads or, if it
was saved since the last look, as the world opens. A mixin into `LevelChunk` marks a chunk once a
block at its surface changes, and the chunk is looked at a few seconds after the last change while
still loaded, so a build shows in the far view as soon as the player moves past the game's own
chunks, however quickly it went up. Chunks without the mark are looked at only if players spent a
few minutes near them (chunks changed before Far View was installed, or by mods that write blocks
some other way). A marked chunk, or one beside a changed chunk, counts as changed with a single
column built on (a tower a block wide; the end of a build over the border); others need three, so
that the ways the game's ground differs from the generator's don't count. What it found is
kept with the world's save (`EditedCache`: each changed chunk's columns packed, and its summary),
read before the far view makes its first tile, so a world opened again is read only where its save
changed since. The file is a cache of the save and is never trusted over it: a chunk whose save is
from another time than the file says is looked at again, and a file that isn't sound is ignored.
Past 16 blocks a column, where a column stands for whole chunks, a changed chunk is drawn from its
summary: how high it was built and in what blocks. A source is called from several threads at
once.

### What is drawn

From the camera outward:

* The game's own chunks. A per-frame mask says which chunks the game draws, so the far view stays
  out of them. With Sodium, a chunk counts as the game's only once Sodium has built it
  (`GameSections`), or there would be a hole for a few frames.
* The band (`FarRings`, `FarBand`): land built of blocks. The first ring has a column a block; each
  ring outside it has columns twice as wide and reaches twice as far, so a column stays a pixel or
  two across. Where two rings overlap, the finer one is drawn.
* The levels (`FarSampler`, `FarRenderer`): a plain surface to the horizon, a coloured sample of
  ground per point. Each level is a window of 256 × 256 samples round the camera, twice as far apart
  as the level inside it. A window is made of tiles that keep their slots as it moves, so moving
  samples only the tiles it gains.
* Trees past the band, as simple shapes (`FarTrees`).

Everything is drawn into the game's own picture and depth before its terrain is, and mixins move the
camera's far plane and the fog out to the far view's edge. Without a shader pack, drawing goes
through the game's GPU layer and never straight to OpenGL, so it works on the game's Vulkan backend.

### Shader packs

An Iris shader pack replaces the game's shaders and knows nothing of the far view's. Packs that
support Distant Horizons do have programs for far land (`dh_terrain`, `dh_water`), so the far view
uses those: the Iris mixins tell Iris that far terrain is present, `DhMesh` builds the land as
Distant Horizons' vertices, and the pipeline class for the Iris installed makes the pack's programs
and the far terrain's depth, which the pack's passes read.

Iris 1.12 rewrote its support for Distant Horizons, so there are two of each part, and
`IrisMixins` (the plugin of `sprezfarview.compat.mixins.json`) applies the hooks for the Iris
installed as the game starts. Before 1.12, `IrisDHCompatMixin` hooks Iris, `IrisFarPipeline` makes
the programs, the meshes are kept in OpenGL's own buffers (`DhBuffer`) and drawn in the far view's
pass; only this path uses OpenGL itself. From 1.12, `IrisDHCompat12Mixin` hooks Iris,
`IrisFarPipeline12` and `IrisFarProgram12` make the programs through Iris's own GPU backend, the
meshes are kept in the game's GPU buffers (`DhPages`), and they are drawn when Iris asks for far
terrain (its `renderLodPass`), so this path works on the game's Vulkan backend too. Iris 1.12's own
drawing for Distant Horizons needs Distant Horizons' classes, so the mixin keeps Iris from making it
while the far view stands in. The code for 1.12 is in `farview/src/iris12`, compiled against Iris
1.12 (the rest is compiled against 1.11) into the same jar; `IrisFar.version()` says which path
runs. Iris's classes are named only in the pipeline, program and hooks classes and the Iris mixins,
which run only with Iris installed. Anywhere else they would fail without it.

### Streaming from a server

On a server the player has no generator, so a server can send the land (`stream/`, off unless
`config/sprezfarview-server.json` turns it on). `StreamClient` is a `FarSource` that asks the server
for the same tiles it would ask a generator for, most wanted first. `StreamServer` makes each tile
once, keeps it in memory and on disk, and sends it to whoever asks. Changed chunks are sent as they
change. Block states are sent as numbers from a list that only grows (`StreamPalette`), since the
game's own numbers depend on which mods are installed.

The messages (`FarPayloads`) go in this order. The player's Far View says `Hi` with its protocol
number. A server that streams, and speaks the same protocol, answers `Hello` once a connection:
the world's id, which names what the player keeps of it on disk, and its source's name. The player
says `Join`: the world and what it keeps of its list of states and biomes. The server answers
`Welcome` (whether that stands, or is to be thrown away) and an `EditIndex` of the chunks players
have changed. From then on the player sends `Ask` for tiles and `AskEdits` for changed chunks it
lacks, and the server sends `Palette` (new names on the list) before the `Tile` or `Edit` that
needs them, and an `Edit` for every chunk that changes. A change to any message needs a new
`PROTOCOL` number: a server doesn't stream to a player of another. So does a change to the tiles
the far view asks for (`FarAsks`), which a server of the old protocol would refuse.

Neither side trusts the other:

* `TileCodec` refuses anything that isn't one whole, well-formed tile. It checks every count against
  a limit and the bytes that are left, and allocates nothing a message of that length couldn't fill.
* The server answers only tiles of the shapes the far view asks for, and only within the far
  view's reach of the player who asks (`FarAsks`). It doesn't answer other asks, and stops streaming
  to a player who keeps making them. It answers `Hi` and `Join` once a connection, limits how many
  tiles (and bytes of them) and changed chunks a player may have waiting and how many messages it
  is sent a tick (`StreamLimits`), and can limit the bytes a second each is sent.
* Files on both sides have a limit of bytes and of tiles (`TileStore`), and a player keeps the far
  land of only the last eight servers' worlds, so a server can't fill a player's disk, nor a player
  a server's memory.

### Threads

The render thread owns everything that is drawn and decides what is wanted. Sampling and building
meshes happens on the far view's own threads, a quarter of the processors at low priority, from one
queue for all its parts, nearest and most looked at first (`Ranked`). Changed chunks are read on
threads of their own, and a streaming server has others for sampling and sending. Class comments say
which thread each method belongs to. While the camera moves faster than 50 blocks a second, the
finest ring makes nothing new: planning land block by block takes the generator away from the game's
own chunks, which the player is about to need.

## The tuner

`tuner/` is a desktop app made with Tauri: a Rust backend (`src-tauri/`) that calls `terrain-core`
and `mc-export`, and a web page (`src/`) that draws with three.js. It is where continents and biomes
are shaped. [TUNER.md](TUNER.md) is the guide for players.

The backend builds a continent and sends squares of columns to the page as one binary message per
change, with a JSON header. Sliders are built from the schema the Rust code publishes (`panel.js`),
tick boxes for settings whose unit is "on/off", so a new parameter needs no work here. Most sliders
only touch what columns read, and those reuse the continent already built (`continent_key`). A
change that starts while a build is running cancels it, which is why `build_with` keeps asking
`cancelled`. `renderer.js` draws the land in rings round the camera, with real blocks near it, and
`forest.js` the trees and plants, with the block models of the mod and of the player's own
Minecraft.

The tuner can export an area as a playable save, or send a whole world to the game as
`config/terraintool/world.json`, which new worlds then use instead of the built-in continents.

The program carries everything it needs, so that the released one runs from any folder: the page,
and the mod's blockstates, models and block textures (with `art/` over them, as in the jars), which
`build.rs` builds in. Vanilla's blocks come from the player's own Minecraft jar. The page runs under
a strict content security policy (`tauri.conf.json`), and what comes from a file, like a
continent's or a species' name, goes into it as text, never as markup, so that a preset someone
shares can't run script in the app. The About box lists the [References](#references) below, which
`vite.config.js` reads from this file when the page is built: keep them a list of `* ` lines.

Its icon, `tuner/app-icon.png`, is the Sprez mark, white on the splash screen's dark blue. The
icons in `src-tauri/icons` are made from it with `npm run tauri icon app-icon.png` (in `tuner/`).

## Performance

The parts that take time:

* `Ctx::sample` is the hottest code, about 70% of the work of planning a tile. A tile of 256 blocks
  square samples about 310, because of its margin. Nothing in it may allocate.
* Caves and ores come next, worked out for every chunk filled. The caves' noise is sampled every
  four blocks and interpolated.
* A continent is the most expensive thing to make (a second or two), so it is built before it is
  needed: `Lookahead` watches where each player is heading. `Gen` keeps 8 for chunks, 48 for the far
  view and 48 tiles. A cache too small to hold what is in use rebuilds the same continents
  repeatedly, which is why the far view has its own.
* The generator's threads are half the processors, and on Windows they run at lower priority than
  the game, so that building a continent doesn't cost the render thread a frame.
* A world 1088 blocks tall has 68 sections a chunk against vanilla's 24, so anything the game keeps
  per section costs nearly three times as much. `PalettedContainerMixin` exists for that.
* A branch has 8,512 block states and a multipart model of 147 parts. This Minecraft bakes a
  multipart model once per state, each with its own copy of every part, which came to 5.5 GB for the
  ten branches. `MultiPartMixin` and `SelectorMixin` have SRTG's blocks bake theirs once
  (`SharedMultiParts`); 26.x does this itself.
* The stutter players notice is mostly Java's garbage collector, so what the Java side allocates per
  chunk matters more than its speed.

`crates/mc-native/examples/chunk_bench.rs` times the generator and prints a digest, for showing that
an optimisation changed nothing. `-Dterraintool.profile=true` shows where chunk generation's time
goes in the game.

## References

The published methods the code is built on, and where each is used.

* Cordonnier et al. (2016), *Large Scale Terrain Generation from Tectonic Uplift and Fluvial
  Erosion*, Computer Graphics Forum 35(2). The way a region's mountains are made: its uplift worn
  down by its rivers (`region.rs`).
* Braun and Willett (2013), *A very efficient O(n), implicit and parallel method to solve the stream
  power equation governing fluvial incision and landscape evolution*, Geomorphology 180–181. The
  erosion solver (`region.rs`, and the gully pass in `detail.rs`).
* Barnes, Lehman and Mulla (2014), *Priority-Flood: An optimal depression-filling and
  watershed-labeling algorithm for digital elevation models*, Computers & Geosciences 62. Filling
  hollows to their spill level, so that all water finds the sea (`grid.rs`).
* O'Callaghan and Mark (1984), *The extraction of drainage networks from digital elevation data*,
  Computer Vision, Graphics, and Image Processing 28. Water flowing to the lowest of a cell's eight
  neighbours (`grid.rs`).
* Perron, Dietrich and Kirchner (2008), *Controls on the spacing of first-order valleys*, Journal of
  Geophysical Research: Earth Surface 113. How fast slopes soften, set from the valley spacing a
  biome asks for (`region.rs`).
* Leopold and Maddock (1953), *The hydraulic geometry of stream channels and some physiographic
  implications*, U.S. Geological Survey Professional Paper 252. A river's width and depth from the
  water it carries (`continent.rs`).
* Leopold and Wolman (1960), *River meanders*, Geological Society of America Bulletin 71. Meanders
  about eleven channel widths long (`continent.rs`).
* Aurenhammer (1987), *Power diagrams: properties, algorithms and applications*, SIAM Journal on
  Computing 16(1). How a continent is cut into regions (`layout.rs`).
* Perlin (2001), *Noise hardware*, in the SIGGRAPH 2001 course notes *Real-Time Shading*, and
  Gustavson (2005), *Simplex noise demystified*. The 2D simplex noise in `noise.rs`.
* Perlin (2002), *Improving noise*, ACM Transactions on Graphics 21(3). The 3D gradient noise the
  caves are carved from (`caves.rs`).
* Musgrave, in Ebert et al. (2003), *Texturing and Modeling: A Procedural Approach*, third edition.
  The ridged multifractal noise in `noise.rs`.
* Runions, Lane and Prusinkiewicz (2007), *Modeling trees with a space colonization algorithm*,
  Eurographics Workshop on Natural Phenomena. How broadleaf trees branch (`flora/grow.rs`).
