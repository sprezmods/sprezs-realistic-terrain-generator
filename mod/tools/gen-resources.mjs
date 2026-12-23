// Generates the mod's block resources (layers, branches, foliage, plants): blockstates, block
// and item models, loot tables, block tags and English names. Plant textures come from
// tools/gen-textures.mjs. Run from the mod folder after changing the list below:
//
//   node tools/gen-resources.mjs
//
// The block names must match ModBlocks.java. A file art/ has (a human-made model, say) is left
// to it, and only what this wrote before is ever taken out (tools/written.mjs).
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Written } from './written.mjs';

const NS = 'terraintool';

// Vanilla block tags each full block is in (resolved through nested tags, Minecraft 26.3)
// that its layer shares: what plants it supports, which mobs spawn on it, ambient sounds.
// Left out on purpose: tags for things that would sit on a layer as full blocks and float
// (pumpkin and melon stems, dripleaf) and moss spreading. Soil layers do turn into farmland
// and paths (whole blocks: tilling or treading the ground levels it up). Derived by resolving data/minecraft/tags/block from the
// game jar and keeping supports_*, *_spawnable_on, valid_spawn, azalea_grows_on,
// overrides_mushroom_light_requirement, huge_*_mushroom_can_place_on and the desert sound tags.
const TILLED = ['turns_into_farmland', 'turns_into_dirt_path'];
const SOIL_SUPPORTS = ['supports_azalea', 'supports_bamboo', 'supports_crimson_fungus', 'supports_crimson_roots',
  'supports_dry_vegetation', 'supports_mangrove_propagule', 'supports_nether_sprouts', 'supports_sugar_cane',
  'supports_vegetation', 'supports_warped_fungus', 'supports_warped_roots', 'supports_wither_rose',
  'azalea_grows_on', 'huge_brown_mushroom_can_place_on', 'huge_red_mushroom_can_place_on'];
const SAND = ['azalea_grows_on', 'camels_spawnable_on', 'camel_sand_step_sound_blocks', 'supports_bamboo', 'supports_cactus',
  'supports_dry_vegetation', 'supports_sugar_cane', 'triggers_ambient_desert_dry_vegetation_block_sounds',
  'triggers_ambient_desert_sand_block_sounds'];

// textures: top/side/bottom (vanilla block textures). `overlay` is a tinted second skin on
// the sides, as grass blocks have. `drops`: what the layer drops without silk touch, if not
// itself (grass and podzol drop dirt, as their full blocks do).
const LAYERS = [
  {
    name: 'grass_layer', title: 'Grass Layer', tool: 'shovel', tint: true, drops: 'dirt_layer',
    top: 'grass_block_top', side: 'grass_block_side', bottom: 'dirt', overlay: 'grass_block_side_overlay',
    tags: [...SOIL_SUPPORTS, ...TILLED, 'animals_spawnable_on', 'armadillo_spawnable_on', 'foxes_spawnable_on', 'frogs_spawnable_on',
      'goats_spawnable_on', 'parrots_spawnable_on', 'rabbits_spawnable_on', 'valid_spawn', 'wolves_spawnable_on'],
  },
  // Animals stand on bare earth, moor and moss as on grass (the continents' fauna live on them).
  { name: 'dirt_layer', title: 'Dirt Layer', tool: 'shovel', all: 'dirt', tags: [...SOIL_SUPPORTS, ...TILLED, 'animals_spawnable_on'] },
  {
    name: 'coarse_dirt_layer', title: 'Coarse Dirt Layer', tool: 'shovel', all: 'coarse_dirt',
    tags: [...SOIL_SUPPORTS, 'turns_into_dirt_path', 'animals_spawnable_on', 'armadillo_spawnable_on', 'foxes_spawnable_on', 'rabbits_spawnable_on', 'wolves_spawnable_on'],
  },
  {
    name: 'podzol_layer', title: 'Podzol Layer', tool: 'shovel', top: 'podzol_top', side: 'podzol_side', bottom: 'dirt',
    drops: 'dirt_layer',
    tags: [...SOIL_SUPPORTS, 'turns_into_dirt_path', 'animals_spawnable_on', 'foxes_spawnable_on', 'goats_spawnable_on', 'overrides_mushroom_light_requirement', 'rabbits_spawnable_on', 'valid_spawn',
      'wolves_spawnable_on'],
  },
  { name: 'mud_layer', title: 'Mud Layer', tool: 'shovel', all: 'mud', tags: [...SOIL_SUPPORTS, 'frogs_spawnable_on'] },
  { name: 'moss_layer', title: 'Moss Layer', tool: 'hoe', all: 'moss_block', tags: [...SOIL_SUPPORTS, 'animals_spawnable_on', 'frogs_spawnable_on'] },
  { name: 'sand_layer', title: 'Sand Layer', tool: 'shovel', all: 'sand', tags: [...SAND, 'rabbits_spawnable_on'] },
  { name: 'red_sand_layer', title: 'Red Sand Layer', tool: 'shovel', all: 'red_sand', tags: [...SAND, 'armadillo_spawnable_on'] },
  { name: 'gravel_layer', title: 'Gravel Layer', tool: 'shovel', all: 'gravel', tags: ['goats_spawnable_on', 'supports_bamboo'] },
  { name: 'stone_layer', title: 'Stone Layer', tool: 'pickaxe', all: 'stone', tags: ['bats_spawnable_on', 'goats_spawnable_on'] },
  { name: 'andesite_layer', title: 'Andesite Layer', tool: 'pickaxe', all: 'andesite', tags: ['bats_spawnable_on'] },
  { name: 'tuff_layer', title: 'Tuff Layer', tool: 'pickaxe', all: 'tuff', tags: ['bats_spawnable_on'] },
  { name: 'smooth_basalt_layer', title: 'Smooth Basalt Layer', tool: 'pickaxe', all: 'smooth_basalt' },
];

const MAX_LAYERS = 8;
// The item shows a half-height block: one 2 px layer is too thin to read in the inventory.
const ITEM_LAYERS = 4;
const SIDES = ['north', 'south', 'west', 'east'];

// (Not where art/ has a human-made file: tools/written.mjs.)
const written = new Written('gen-resources');
function write(path, value) {
  written.write(path, JSON.stringify(value, null, 2) + '\n');
}

const tex = (t) => `minecraft:block/${t}`;
// The generator's tree species (trees/species.json): each has a sapling, and foliage drops
// the saplings of the species that wear it.
const SPECIES = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'trees', 'species.json'), 'utf8'));
const saplingsOf = (leaf) => SPECIES.filter((s) => s.form !== 'cactus' && s.leaf === leaf).map((s) => `${s.id}_sapling`);
const modelName = (l, h) => `${l.name}_height${h}`;

// Snowy: snow lies on the layer (LayerBlock.SNOWY): a snow top, and on grass and podzol the
// snowy side vanilla gives their full blocks.
function model(l, h, snowy = false) {
  const top = snowy ? "snow" : l.all ?? l.top, bottom = l.all ?? l.bottom;
  const side = snowy && l.overlay ? "grass_block_snow" : snowy && l.name === "podzol_layer" ? "grass_block_snow" : l.all ?? l.side;
  const textures = { particle: tex(l.all ?? bottom), top: tex(top), side: tex(side), bottom: tex(bottom) };
  const overlay = l.overlay && !snowy;
  if (overlay) textures.overlay = tex(l.overlay);
  const tint = l.tint && !snowy ? { tintindex: 0 } : {};
  const full = h === 16;
  // Sides show the top h px of the texture, so a grass fringe stays at the top edge.
  const sideFace = (texture, extra) => Object.fromEntries(
    SIDES.map((d) => [d, { uv: [0, 0, 16, h], texture, cullface: d, ...extra }]),
  );
  const elements = [{
    from: [0, 0, 0],
    to: [16, h, 16],
    faces: {
      down: { uv: [0, 0, 16, 16], texture: '#bottom', cullface: 'down' },
      up: { uv: [0, 0, 16, 16], texture: '#top', ...(full ? { cullface: 'up' } : {}), ...tint },
      ...sideFace('#side', {}),
    },
  }];
  if (overlay) elements.push({ from: [0, 0, 0], to: [16, h, 16], faces: sideFace('#overlay', { tintindex: 0 }) });
  return { parent: 'minecraft:block/block', textures, elements };
}

// One of these per layer count: a layer block drops one item per layer.
function countByLayers(id) {
  const modifiers = [];
  for (let n = 2; n <= MAX_LAYERS; n++) {
    modifiers.push({
      type: 'minecraft:set_count',
      condition: { type: 'minecraft:match_block', blocks: id, state: { layers: String(n) } },
      count: n,
    });
  }
  return modifiers;
}

function lootTable(l) {
  const id = `${NS}:${l.name}`;
  const item = (name, condition) => ({ type: 'minecraft:item', condition, modifier: countByLayers(id), name: `${NS}:${name}` });
  const entry = l.drops
    ? { type: 'minecraft:alternatives', children: [item(l.name, 'minecraft:tool/can_silk_touch'), item(l.drops, { type: 'minecraft:survives_explosion' })] }
    : item(l.name, { type: 'minecraft:survives_explosion' });
  return { type: 'minecraft:block', pools: [{ entries: [entry], rolls: 1 }], random_sequence: `${NS}:blocks/${l.name}` };
}


const tags = {
  // Water and falling things stop at layers, as they do at slabs; heightmaps count them.
  blocks_motion_no_leaves: LAYERS.map((l) => l.name),
};
const lang = {};
for (const l of LAYERS) {
  const variants = {};
  for (let n = 1; n <= MAX_LAYERS; n++) {
    const h = n * 2;
    write(`assets/${NS}/models/block/${modelName(l, h)}.json`, model(l, h));
    write(`assets/${NS}/models/block/${modelName(l, h)}_snowy.json`, model(l, h, true));
    variants[`layers=${n},snowy=false`] = { model: `${NS}:block/${modelName(l, h)}` };
    variants[`layers=${n},snowy=true`] = { model: `${NS}:block/${modelName(l, h)}_snowy` };
  }
  write(`assets/${NS}/blockstates/${l.name}.json`, { variants });
  const itemModel = { type: 'minecraft:model', model: `${NS}:block/${modelName(l, ITEM_LAYERS * 2)}` };
  if (l.tint) itemModel.tints = [{ type: 'minecraft:grass', downfall: 1.0, temperature: 0.5 }];
  write(`assets/${NS}/items/${l.name}.json`, { model: itemModel });
  write(`data/${NS}/loot_table/blocks/${l.name}.json`, lootTable(l));
  // Snow falls on layers (and covers them, see SnowLayerBlockMixin).
  for (const t of [`mineable/${l.tool}`, "snow_layer_can_survive_on", ...(l.tags ?? [])]) (tags[t] ??= []).push(l.name);
  lang[`block.${NS}.${l.name}`] = l.title;
}
// Trees: branch blocks per bark (2-14 px stems with arms to any face, and diagonally) and
// foliage per leaf. Same lists as ModBlocks.java and terrain-core's flora module (WOODS,
// LEAVES).
const WOODS = ['oak', 'spruce', 'birch', 'dark_oak', 'acacia', 'poplar', 'cherry', 'pale_oak', 'mangrove', 'jungle'];
// The mod's own foliage, textures from tools/gen-textures.mjs (foliage_<leaf>): `kind` is its
// model. Sprays are conifer foliage reaching out from the trunk (the block's facing).
const FOLIAGE = [
  { leaf: 'oak', kind: 'broad' },
  { leaf: 'birch', kind: 'broad' },
  { leaf: 'dark_oak', kind: 'broad' },
  { leaf: 'acacia', kind: 'flat' },
  { leaf: 'spruce', kind: 'spray' },
  { leaf: 'pine', kind: 'tufts' },
  { leaf: 'maple', kind: 'broad' },
  { leaf: 'beech', kind: 'broad' },
  { leaf: 'aspen', kind: 'broad' },
  { leaf: 'hawthorn', kind: 'broad' },
  { leaf: 'juniper', kind: 'broad' },
  { leaf: 'willow', kind: 'hanging' },
  { leaf: 'fir', kind: 'spray' },
  { leaf: 'mangrove', kind: 'broad' },
  { leaf: 'palm', kind: 'frond' },
  { leaf: 'fan_palm', kind: 'fan' },
  { leaf: 'larch', kind: 'spray' },
];
// Leaves the generator doesn't use yet keep vanilla's textures (tinted as vanilla's are) on
// the first version's leaf cube with fins.
const FOLIAGE_TINT = -12012264; // vanilla oak leaves item
const LEGACY_FOLIAGE = [
  { leaf: 'jungle', texture: 'jungle_leaves', tint: FOLIAGE_TINT },
  { leaf: 'cherry', texture: 'cherry_leaves' },
  { leaf: 'azalea', texture: 'azalea_leaves' },
  { leaf: 'pale_oak', texture: 'pale_oak_leaves' },
  { leaf: 'orange_poplar', texture: 'orange_poplar_leaves' },
  { leaf: 'red_poplar', texture: 'red_poplar_leaves' },
  { leaf: 'yellow_poplar', texture: 'yellow_poplar_leaves' },
];
const THICKNESSES = [1, 2, 3, 4, 5, 6, 7]; // half the stem's width, in px
const FACES = ['north', 'east', 'south', 'west', 'up', 'down'];
const title = (id) => id.split('_').map((w) => w[0].toUpperCase() + w.slice(1)).join(' ');

// A bark face whose grain (the texture's vertical) runs along `axis`. UVs follow the
// position along the grain, so bark continues from element to element and block to block.
function barkFace(face, [x1, y1, z1], [x2, y2, z2], axis, texture) {
  const f = { texture };
  if (axis === 'z' && (face === 'east' || face === 'west')) Object.assign(f, { uv: [16 - y2, z1, 16 - y1, z2], rotation: 90 });
  if (axis === 'x' && (face === 'north' || face === 'south')) Object.assign(f, { uv: [16 - y2, x1, 16 - y1, x2], rotation: 90 });
  if (axis === 'x' && (face === 'up' || face === 'down')) Object.assign(f, { uv: [z1, x1, z2, x2], rotation: 90 });
  return f;
}

// `ends`: texture for the faces across the grain (cut ends), if not bark.
function barkElement(from, to, axis, { omit = [], cull = null, ends = null } = {}) {
  const across = { x: ['east', 'west'], y: ['up', 'down'], z: ['north', 'south'] }[axis];
  const faces = {};
  for (const face of FACES) {
    if (omit.includes(face)) continue;
    faces[face] = barkFace(face, from, to, axis, ends && across.includes(face) ? ends : '#bark');
    if (face === cull) faces[face].cullface = cull;
  }
  return { from, to, faces };
}

// An arm reaches from the stem to one face of the block.
function armElement(dir, t) {
  const lo = 8 - t, hi = 8 + t;
  switch (dir) {
    case 'north': return barkElement([lo, lo, 0], [hi, hi, lo], 'z', { omit: ['south'], cull: 'north' });
    case 'south': return barkElement([lo, lo, hi], [hi, hi, 16], 'z', { omit: ['north'], cull: 'south' });
    case 'west': return barkElement([0, lo, lo], [lo, hi, hi], 'x', { omit: ['east'], cull: 'west' });
    case 'east': return barkElement([hi, lo, lo], [16, hi, hi], 'x', { omit: ['west'], cull: 'east' });
    case 'up': return barkElement([lo, hi, lo], [hi, 16, hi], 'y', { omit: ['down'], cull: 'up' });
    case 'down': return barkElement([lo, 0, lo], [hi, lo, hi], 'y', { omit: ['up'], cull: 'down' });
  }
}

// Diagonal half arms: from the stem to the middle of an edge, toward the neighbour across it
// (Diagonal.java). Rods through a block are two opposite halves.
const DIAGONALS = {
  nu: [0, 1, -1], nd: [0, -1, -1], su: [0, 1, 1], sd: [0, -1, 1], eu: [1, 1, 0], ed: [1, -1, 0],
  wu: [-1, 1, 0], wd: [-1, -1, 0], ne: [1, 0, -1], nw: [-1, 0, -1], se: [1, 0, 1], sw: [-1, 0, 1],
};
const RODS = { nu_sd: ['nu', 'sd'], nd_su: ['nd', 'su'], eu_wd: ['eu', 'wd'], ed_wu: ['ed', 'wu'], ne_sw: ['ne', 'sw'], nw_se: ['nw', 'se'] };
const deg = (rad) => Math.round((rad * 180) / Math.PI * 1000) / 1000;
function diagonalElement(d, t) {
  const [dx, dy, dz] = DIAGONALS[d];
  const lo = 8 - t, hi = 8 + t;
  const L = Math.SQRT2 * 8;
  // An arm along +x (or +z) out of the stem, turned onto the diagonal. Its bark UVs run along
  // its own length (0..L), as an unturned arm's do along the block.
  const turned = (axis, from, to, uvFrom, uvTo, omit, rotation) => {
    const e = barkElement(uvFrom, uvTo, axis, { omit });
    return { from, to, faces: e.faces, rotation: { origin: [8, 8, 8], x: 0, y: 0, z: 0, ...rotation } };
  };
  if (dz === 0) return turned('x', [8, lo, lo], [8 + L, hi, hi], [0, lo, lo], [L, hi, hi], ['west'], { z: deg(Math.atan2(dy, dx)) });
  if (dy === 0) return turned('x', [8, lo, lo], [8 + L, hi, hi], [0, lo, lo], [L, hi, hi], ['west'], { y: deg(Math.atan2(-dz, dx)) });
  return turned('z', [lo, lo, 8], [hi, hi, 8 + L], [lo, lo, 0], [hi, hi, L], ['north'], { x: deg(Math.atan2(-dy, dz)) });
}

const template = (elements, textures, extra = {}) => ({ parent: 'minecraft:block/block', textures, ...extra, elements });
const branchParts = (t) => [...['x', 'y', 'z'].map((a) => `core_${a}${t}`), ...FACES.map((d) => `${d}${t}`), ...Object.keys(DIAGONALS).map((d) => `diag_${d}${t}`)];
for (const t of THICKNESSES) {
  const lo = 8 - t, hi = 8 + t;
  // The stem's core, its grain along the way the branch runs through it.
  for (const axis of ['x', 'y', 'z']) {
    write(`assets/${NS}/models/block/template_branch_core_${axis}${t}.json`,
      template([barkElement([lo, lo, lo], [hi, hi, hi], axis)], { particle: '#bark' }));
  }
  for (const dir of FACES) {
    write(`assets/${NS}/models/block/template_branch_${dir}${t}.json`, template([armElement(dir, t)], { particle: '#bark' }));
  }
  for (const d of Object.keys(DIAGONALS)) {
    write(`assets/${NS}/models/block/template_branch_diag_${d}${t}.json`, template([diagonalElement(d, t)], { particle: '#bark' }));
  }
}
// Items show a straight 8 px pole with cut ends.
write(`assets/${NS}/models/block/template_branch_item.json`,
  template([barkElement([4, 0, 4], [12, 16, 12], 'y', { ends: '#end' })], { particle: '#bark' }));

// Each thickness: a core along the branch's run (upright unless it only runs sideways; none
// inside a diagonal rod, whose halves meet in the middle), an arm per connected face, and its
// diagonal halves.
function branchBlockstate(name) {
  const multipart = [];
  const part = (model, when) => multipart.push({ apply: { model: `${NS}:block/${name}_${model}` }, when });
  const notRod = ['none', ...Object.keys(DIAGONALS)].join('|');
  for (const t of THICKNESSES) {
    const th = { thickness: String(t) };
    const flat = { ...th, up: 'false', down: 'false' };
    const across = { ...flat, east: 'false', west: 'false' };
    part(`core_y${t}`, { OR: [{ ...th, up: 'true' }, { ...th, down: 'true' }, { ...across, north: 'false', south: 'false', diagonal: notRod }] });
    part(`core_x${t}`, { OR: [{ ...flat, east: 'true' }, { ...flat, west: 'true' }] });
    part(`core_z${t}`, { OR: [{ ...across, north: 'true' }, { ...across, south: 'true' }] });
    for (const dir of FACES) part(`${dir}${t}`, { ...th, [dir]: 'true' });
    for (const d of Object.keys(DIAGONALS)) {
      const rod = Object.keys(RODS).find((r) => RODS[r].includes(d));
      part(`diag_${d}${t}`, { ...th, diagonal: `${d}|${rod}` });
    }
  }
  return { multipart };
}

// Wood drops (mod 0.8.1). A branch or fallen log gives the wood it holds: a log is four planks,
// so a piece `w` px across gives 4 (w/16)^2 planks, or twice that in sticks below one plank,
// the fraction as a chance of one more. Silk touch keeps it whole. A branch half a block across
// or more (trunks, big limbs) gives a whole log, to make planks of as a vanilla log is.
function woodLoot(name, wood, thicknesses, logs = false) {
  const children = [{ type: 'minecraft:item', condition: 'minecraft:tool/can_silk_touch', name: `${NS}:${name}` }];
  for (const t of thicknesses) {
    const planks = 4 * ((2 * t) / 16) ** 2;
    const [item, amount] = logs && 2 * t >= 8 ? [`minecraft:${wood}_log`, 1]
      : planks >= 1 ? [`minecraft:${wood}_planks`, planks] : ['minecraft:stick', 2 * planks];
    const whole = Math.floor(amount + 1e-6);
    const frac = Math.round((amount - whole) * 1000) / 1000;
    const modifier = [];
    if (whole > 0 && frac >= 0.05) {
      modifier.push({ type: 'minecraft:set_count', count: whole });
      modifier.push({ type: 'minecraft:set_count', count: { type: 'minecraft:binomial', n: 1, p: frac }, add: true });
    } else if (whole > 0) {
      if (whole > 1) modifier.push({ type: 'minecraft:set_count', count: whole });
    } else {
      modifier.push({ type: 'minecraft:set_count', count: { type: 'minecraft:binomial', n: 1, p: frac } });
    }
    children.push({
      type: 'minecraft:item',
      condition: { type: 'minecraft:match_block', blocks: `${NS}:${name}`, state: { thickness: String(t) } },
      ...(modifier.length ? { modifier } : {}),
      name: item,
    });
  }
  return {
    type: 'minecraft:block',
    pools: [{ condition: { type: 'minecraft:survives_explosion' }, entries: [{ type: 'minecraft:alternatives', children }], rolls: 1 }],
    random_sequence: `${NS}:blocks/${name}`,
  };
}

// A kept piece crafts into the wood an average one gives.
function woodRecipe(name, result, count) {
  write(`data/${NS}/recipe/${name}_to_${result.split(':')[1]}.json`, {
    type: 'minecraft:crafting_shapeless',
    category: 'misc',
    ingredients: [`${NS}:${name}`],
    result: { count, id: result },
  });
}

for (const wood of WOODS) {
  const name = `${wood}_branch`;
  const textures = { bark: `minecraft:block/${wood}_log`, particle: `minecraft:block/${wood}_log` };
  for (const t of THICKNESSES) {
    for (const m of branchParts(t)) {
      write(`assets/${NS}/models/block/${name}_${m}.json`, { parent: `${NS}:block/template_branch_${m}`, textures });
    }
  }
  write(`assets/${NS}/models/block/${name}_item.json`,
    { parent: `${NS}:block/template_branch_item`, textures: { ...textures, end: `minecraft:block/${wood}_log_top` } });
  write(`assets/${NS}/blockstates/${name}.json`, branchBlockstate(name));
  write(`assets/${NS}/items/${name}.json`, { model: { type: 'minecraft:model', model: `${NS}:block/${name}_item` } });
  write(`data/${NS}/loot_table/blocks/${name}.json`, woodLoot(name, wood, THICKNESSES, true));
  woodRecipe(name, 'minecraft:stick', 1);
  // Logs to the game: leaves near them don't decay, and they burn like logs.
  for (const tag of ['mineable/axe', 'logs_that_burn']) (tags[tag] ??= []).push(name);
  // Cocoa hangs on jungle wood: a cacao's trunk is its branches.
  if (wood === 'jungle') (tags.jungle_logs ??= []).push(name);
  lang[`block.${NS}.${name}`] = `${title(wood)} Branch`;
}

// Leaf litter (vanilla's LeafLitterBlock: 1-4 segments and a facing) with our own texture, not
// tinted. As vanilla draws it: a flat sheet over the north-west quarter (1), the west half (2,
// and 3 with the south-east quarter) or the whole block (4), turned to the facing.
const LITTER_PARTS = [[0, 0, 8, 8], [0, 0, 8, 16], [8, 8, 16, 16], [0, 0, 16, 16]];
LITTER_PARTS.forEach(([x0, z0, x1, z1], i) => {
  const n = i + 1;
  write(`assets/${NS}/models/block/leaf_litter_${n}.json`, {
    ambientocclusion: false,
    textures: { particle: `${NS}:block/leaf_litter`, texture: `${NS}:block/leaf_litter` },
    elements: [{ from: [x0, 0.25, z0], to: [x1, 0.25, z1], faces: { up: { uv: [x0, z0, x1, z1], texture: '#texture' }, down: { uv: [x0, z1, x1, z0], texture: '#texture' } } }],
  });
});
write(`assets/${NS}/blockstates/leaf_litter.json`, {
  multipart: [[1, '1'], [2, '2|3'], [3, '3'], [4, '4']].flatMap(([n, amounts]) =>
    [['north', 0], ['east', 90], ['south', 180], ['west', 270]].map(([facing, y]) =>
      ({ apply: { model: `${NS}:block/leaf_litter_${n}`, ...(y ? { y } : {}) }, when: { facing, segment_amount: amounts } }))),
});
write(`assets/${NS}/models/item/leaf_litter.json`, { parent: 'minecraft:item/generated', textures: { layer0: `${NS}:block/leaf_litter` } });
write(`assets/${NS}/items/leaf_litter.json`, { model: { type: 'minecraft:model', model: `${NS}:item/leaf_litter` } });
// One item per segment.
write(`data/${NS}/loot_table/blocks/leaf_litter.json`, {
  type: 'minecraft:block',
  pools: [{
    entries: [{
      type: 'minecraft:item',
      name: `${NS}:leaf_litter`,
      modifier: [
        ...[1, 2, 3, 4].map((n) => ({ type: 'minecraft:set_count', condition: { type: 'minecraft:match_block', blocks: `${NS}:leaf_litter`, state: { segment_amount: String(n) } }, count: n })),
        { type: 'minecraft:explosion_decay' },
      ],
    }],
    rolls: 1,
  }],
  random_sequence: `${NS}:blocks/leaf_litter`,
});
for (const tag of ['replaceable', 'replaceable_by_trees', 'replaceable_by_mushrooms', 'inside_step_sound_blocks', 'washed_away_by_fluids', 'mineable/hoe']) (tags[tag] ??= []).push('leaf_litter');
lang[`block.${NS}.leaf_litter`] = 'Leaf Litter';

// Wall moss (a MultifaceBlock, like glow lichen): a sheet of moss on any of the six faces of
// its block, against the trunk or rock beside it.
write(`assets/${NS}/models/block/wall_moss.json`, {
  parent: 'minecraft:block/block',
  ambientocclusion: false,
  textures: { particle: `${NS}:block/wall_moss`, moss: `${NS}:block/wall_moss` },
  elements: [{ from: [0, 0, 0.1], to: [16, 16, 0.1], faces: { north: { uv: [16, 0, 0, 16], texture: '#moss' }, south: { uv: [0, 0, 16, 16], texture: '#moss' } } }],
});
write(`assets/${NS}/blockstates/wall_moss.json`, {
  multipart: [
    ['north', {}], ['east', { y: 90 }], ['south', { y: 180 }], ['west', { y: 270 }], ['up', { x: 270 }], ['down', { x: 90 }],
  ].map(([face, turn]) => ({ when: { [face]: 'true' }, apply: { model: `${NS}:block/wall_moss`, ...turn, ...(face === 'north' ? {} : { uvlock: true }) } })),
});
write(`assets/${NS}/items/wall_moss.json`, { model: { type: 'minecraft:model', model: `${NS}:item/wall_moss` } });
write(`assets/${NS}/models/item/wall_moss.json`, { parent: 'minecraft:item/generated', textures: { layer0: `${NS}:block/wall_moss` } });
write(`data/${NS}/loot_table/blocks/wall_moss.json`, {
  type: 'minecraft:block',
  pools: [{ condition: { type: 'minecraft:survives_explosion' }, entries: [{ type: 'minecraft:item', name: `${NS}:wall_moss` }], rolls: 1 }],
  random_sequence: `${NS}:blocks/wall_moss`,
});
for (const tag of ['mineable/hoe', 'replaceable']) (tags[tag] ??= []).push('wall_moss');
lang[`block.${NS}.wall_moss`] = 'Wall Moss';

// Fallen logs (FallenLogBlock): a trunk lying along x (turned for z), 4-16 px thick, its
// underside on the block's floor, cut ends showing the log's rings, moss along the top if mossy.
const FALLEN_THICKNESSES = [2, 3, 4, 5, 6, 7, 8]; // half the trunk's width, in px
for (const t of FALLEN_THICKNESSES) {
  const [z1, z2, h] = [8 - t, 8 + t, 2 * t];
  // Bark grain along x; the ends' rings centred on the cut.
  const bark = (uv) => ({ texture: '#bark', uv, rotation: 90 });
  const ring = { texture: '#end', uv: [8 - t, 8 - t, 8 + t, 8 + t] };
  const trunk = {
    from: [0, 0, z1], to: [16, h, z2],
    faces: { north: bark([16 - h, 0, 16, 16]), south: bark([16 - h, 0, 16, 16]), up: bark([z1, 0, z2, 16]), down: bark([z1, 0, z2, 16]), east: ring, west: ring },
  };
  write(`assets/${NS}/models/block/template_fallen_log${t}.json`, template([trunk], { particle: '#bark' }));
  // A cushion of moss along the top, a little wider than it (and joining the next mossy block).
  const moss = (uv) => ({ texture: '#moss', uv });
  const cushion = {
    from: [0, h, z1 - 0.5], to: [16, h + 1, z2 + 0.5],
    faces: { up: moss([z1 - 0.5, 0, z2 + 0.5, 16]), north: moss([0, 15, 16, 16]), south: moss([0, 15, 16, 16]), east: moss([z1, 15, z2, 16]), west: moss([z1, 15, z2, 16]) },
  };
  write(`assets/${NS}/models/block/template_fallen_log_mossy${t}.json`, template([trunk, cushion], { particle: '#bark' }));
}
for (const wood of WOODS) {
  const name = `${wood}_fallen_log`;
  const textures = { bark: `minecraft:block/${wood}_log`, end: `minecraft:block/${wood}_log_top`, particle: `minecraft:block/${wood}_log` };
  const variants = {};
  for (const t of FALLEN_THICKNESSES) {
    for (const mossy of [false, true]) {
      const model = `${NS}:block/${name}${mossy ? '_mossy' : ''}${t}`;
      write(`assets/${NS}/models/block/${name}${mossy ? '_mossy' : ''}${t}.json`, {
        parent: `${NS}:block/template_fallen_log${mossy ? '_mossy' : ''}${t}`,
        textures: mossy ? { ...textures, moss: 'minecraft:block/moss_block' } : textures,
      });
      variants[`axis=x,mossy=${mossy},thickness=${t}`] = { model };
      variants[`axis=z,mossy=${mossy},thickness=${t}`] = { model, y: 90 };
    }
  }
  write(`assets/${NS}/blockstates/${name}.json`, { variants });
  write(`assets/${NS}/items/${name}.json`, { model: { type: 'minecraft:model', model: `${NS}:block/${name}6` } });
  write(`data/${NS}/loot_table/blocks/${name}.json`, woodLoot(name, wood, FALLEN_THICKNESSES));
  woodRecipe(name, `minecraft:${wood}_planks`, 2);
  // Mushrooms grow on rotting logs, in any light.
  for (const tag of ['mineable/axe', 'mushroom_grow_block']) (tags[tag] ??= []).push(name);
  lang[`block.${NS}.${name}`] = `Fallen ${title(wood)} Log`;
}

/**
 * A square plane `S` px across through `centre`, facing south before it is turned (Euler
 * degrees, about `origin`, the centre unless given), drawn both sides with `texture`.
 */
function plane(S, centre, [rx, ry, rz], { texture = '#leaves', tint = true, origin = centre, h = S, rotation } = {}) {
  const [cx, cy, cz] = centre;
  const face = (uv) => ({ uv, texture, ...(tint ? { tintindex: 0 } : {}), ...(rotation ? { rotation } : {}) });
  return {
    from: [cx - S / 2, cy - h / 2, cz],
    to: [cx + S / 2, cy + h / 2, cz],
    rotation: { origin, x: rx, y: ry, z: rz },
    // Seen from the north the texture would be mirrored; flipped, it reads the same way.
    faces: { south: face([0, 0, 16, 16]), north: face([16, 0, 0, 16]) },
  };
}
/** A flat plane (seen from above) `S` px across at height `y`, branchlets toward +z or -z. */
function topPlane(S, x0, y, z0, [rx, ry, rz], origin, flip = false) {
  const face = (uv) => ({ uv, texture: '#leaves', tintindex: 0 });
  const uv = flip ? [0, 16, 16, 0] : [0, 0, 16, 16];
  return { from: [x0, y, z0], to: [x0 + S, y, z0 + S], rotation: { origin, x: rx, y: ry, z: rz }, faces: { up: face(uv), down: face(uv) } };
}

// Foliage models: crossing planes of see-through leaves, each two blocks across, so a crown
// has no block outline and you see light and branches through it. Several shapes per kind,
// each in four turns.
const C = [8, 8, 8];
const FOLIAGE_MODELS = {
  broad: [
    [plane(32, C, [0, 20, 0]), plane(32, C, [0, 110, 0]), plane(32, [8, 9, 8], [78, 0, 12]), plane(28, [8, 7, 8], [40, 62, 0])],
    [plane(32, [7, 8, 9], [0, -15, 0]), plane(32, [9, 8, 7], [0, 72, 6]), plane(32, [8, 7, 8], [-74, 28, 0]), plane(28, [8, 9, 8], [30, -48, 10])],
    [plane(32, C, [0, 45, 10]), plane(32, C, [0, 138, -8]), plane(32, C, [82, 90, 0]), plane(28, C, [-35, 12, 0])],
  ],
  // Acacia: flat layers, mostly level.
  flat: [
    [plane(32, [8, 10, 8], [90, 0, 0]), plane(32, [8, 6, 8], [84, 40, 0]), plane(28, C, [0, 30, 0])],
    [plane(32, [8, 9, 8], [86, 70, 0]), plane(32, [8, 5, 8], [92, 15, 4]), plane(28, C, [0, -40, 0])],
  ],
  // Willow: upright planes hanging below the block.
  hanging: [
    [plane(32, [8, 4, 8], [0, 15, 0]), plane(32, [8, 3, 8], [0, 75, 0]), plane(32, [8, 5, 8], [0, 135, 0])],
    [plane(32, [8, 4, 8], [0, -20, 0]), plane(32, [8, 4, 8], [0, 40, 0]), plane(32, [8, 3, 8], [0, 100, 0])],
  ],
  // Pines: brushes of needles pointing up and out.
  tufts: [
    [plane(32, [8, 10, 8], [0, 0, 0]), plane(32, [8, 10, 8], [0, 60, 0]), plane(32, [8, 10, 8], [0, 120, 0]), plane(28, C, [65, 30, 0])],
    [plane(32, [8, 9, 8], [0, 30, 0]), plane(32, [8, 9, 8], [0, 90, 0]), plane(32, [8, 9, 8], [0, 150, 0]), plane(28, C, [-60, 0, 0])],
  ],
  // Conifer sprays reaching east (out from the trunk), drooping: a side view, a top view with
  // its branchlets to one side, and a second side view turned a little. The trunk end of the
  // texture (u = 0) is toward the trunk.
  spray: [
    [plane(32, [12, 4, 8], [0, 0, -12], { origin: [8, 10, 8] }), topPlane(32, -4, 10, -1.6, [0, 0, -14], [8, 10, 8]),
      plane(28, [12, 5, 8], [0, 32, -22], { origin: [8, 10, 8] })],
    [plane(32, [12, 4, 8], [0, -8, -16], { origin: [8, 10, 8] }), topPlane(32, -4, 10, -14.4, [0, 0, -10], [8, 10, 8], true),
      plane(28, [12, 5, 8], [0, -35, -18], { origin: [8, 10, 8] })],
  ],
  // The leader at the top of a conifer: sprays standing up.
  spray_up: [
    [plane(32, [8, 14, 8], [0, 20, 0], { rotation: 270 }), plane(32, [8, 14, 8], [0, 110, 0], { rotation: 270 })],
  ],
  // A stretch of a palm frond reaching east (out from the crown): a midrib along it and its
  // leaflets hanging from it to both sides in a V, the frond falling a little toward its
  // tip. The texture's top edge is the midrib, its left the end toward the crown.
  frond: [frondSegment(40, -8), frondSegment(52, -16)],
  // The heart of a palm's crown: young fronds standing up.
  frond_up: [
    [plane(28, [8, 14, 8], [0, 25, 0], { rotation: 270 }), plane(28, [8, 14, 8], [0, 115, 0], { rotation: 270 }),
      plane(24, [8, 12, 8], [20, 70, 0], { rotation: 270 })],
  ],
  // A fan palm's leaf reaching east: a fan held up and out at the end of its stalk, and a
  // second, smaller one crossing it.
  fan: [
    [plane(30, [14, 12, 8], [0, 90, -30]), plane(24, [12, 10, 8], [0, 45, -20])],
    [plane(30, [14, 11, 8], [0, 80, -42]), plane(24, [12, 10, 8], [0, 130, -25])],
  ],
  fan_up: [
    [plane(28, [8, 14, 8], [0, 30, 0]), plane(28, [8, 14, 8], [0, 120, 0])],
  ],
};

/**
 * A stretch of palm frond along x, out toward +x: two sheets of leaflets hinged on the midrib
 * (along x at y 10, z 8) and hanging `droop` degrees to either side, the whole tilted `fall`
 * degrees about z (the tip end lower), and a thin midrib. Sheets reach a little past the
 * block at both ends so a frond of several blocks reads as one.
 */
function frondSegment(droop, fall) {
  const origin = [8, 10, 8];
  const face = (uv) => ({ uv, texture: '#leaves', tintindex: 0 });
  const sheet = (z0, z1, angle, up, down) => ({
    from: [-4, 10, z0], to: [20, 10, z1],
    rotation: { origin, x: angle, y: 0, z: fall },
    faces: { up: face(up), down: face(down) },
  });
  const rib = {
    from: [-4, 9.6, 7.6], to: [20, 10.2, 8.4],
    rotation: { origin, x: 0, y: 0, z: fall },
    faces: Object.fromEntries(['north', 'south', 'up', 'down'].map((f) => [f, face([0, 0, 16, 0.5])])),
  };
  return [
    sheet(8, 21, droop, [0, 0, 16, 16], [0, 16, 16, 0]),
    sheet(-5, 8, -droop, [0, 16, 16, 0], [0, 0, 16, 16]),
    rib,
  ];
}
for (const [kind, shapes] of Object.entries(FOLIAGE_MODELS)) {
  shapes.forEach((elements, i) => {
    write(`assets/${NS}/models/block/template_foliage_${kind}_${i}.json`, template(elements, { particle: '#leaves' }));
  });
}

const silkOrShears = { type: 'minecraft:any_of', terms: ['minecraft:tool/can_shear', 'minecraft:tool/can_silk_touch'] };
// Foliage that drops apples now and then, at vanilla oak leaves' rate: the oaks', and the
// hawthorn's (an apple's kin, its haws little apples).
const APPLE_LEAVES = new Set(['oak', 'dark_oak', 'hawthorn']);
const turns = (model) => [0, 90, 180, 270].map((y) => (y ? { model, y } : { model }));
function foliageCommon(name, leaf) {
  // As vanilla leaves: itself to shears or silk touch, else now and then a sapling of a species
  // that wears it (one at random), or a stick.
  const saplings = saplingsOf(leaf);
  write(`data/${NS}/loot_table/blocks/${name}.json`, {
    type: 'minecraft:block',
    pools: [
      { entries: [{ type: 'minecraft:item', condition: silkOrShears, name: `${NS}:${name}` }], rolls: 1 },
      ...(saplings.length ? [{
        condition: {
          type: 'minecraft:all_of',
          terms: [
            { type: 'minecraft:inverted', term: silkOrShears },
            { type: 'minecraft:table_bonus', chances: [0.05, 0.0625, 0.083333336, 0.1], enchantment: 'minecraft:fortune' },
          ],
        },
        entries: saplings.map((s) => ({ type: 'minecraft:item', name: `${NS}:${s}`, modifier: [{ type: 'minecraft:explosion_decay' }] })),
        rolls: 1,
      }] : []),
      {
        condition: { type: 'minecraft:inverted', term: silkOrShears },
        entries: [{
          type: 'minecraft:item',
          condition: { type: 'minecraft:table_bonus', chances: [0.02, 0.022222223, 0.025, 0.033333335, 0.1], enchantment: 'minecraft:fortune' },
          modifier: [{ type: 'minecraft:set_count', count: { type: 'minecraft:uniform', max: 2, min: 1 } }, { type: 'minecraft:explosion_decay' }],
          name: 'minecraft:stick',
        }],
        rolls: 1,
      },
      ...(APPLE_LEAVES.has(leaf) ? [{
        condition: { type: 'minecraft:inverted', term: silkOrShears },
        entries: [{
          type: 'minecraft:item',
          condition: { type: 'minecraft:table_bonus', chances: [0.005, 0.0055555557, 0.00625, 0.008333334, 0.025], enchantment: 'minecraft:fortune' },
          name: 'minecraft:apple',
        }],
        rolls: 1,
      }] : []),
    ],
    random_sequence: `${NS}:blocks/${name}`,
  });
  for (const tag of ['leaves', 'mineable/hoe']) (tags[tag] ??= []).push(name);
  lang[`block.${NS}.${name}`] = `${title(leaf)} Foliage`;
}
for (const f of FOLIAGE) {
  const name = `${f.leaf}_foliage`;
  const textures = { leaves: `${NS}:block/foliage_${f.leaf}`, particle: `${NS}:block/foliage_${f.leaf}` };
  const models = (kind) => FOLIAGE_MODELS[kind].map((_, i) => {
    write(`assets/${NS}/models/block/${name}_${kind}_${i}.json`, { parent: `${NS}:block/template_foliage_${kind}_${i}`, textures });
    return `${NS}:block/${name}_${kind}_${i}`;
  });
  let variants;
  if (FOLIAGE_MODELS[`${f.kind}_up`]) {
    // Facing out from the trunk (sprays, fronds, fans), or up over it.
    const out = models(f.kind);
    const up = models(`${f.kind}_up`);
    const facing = (y) => out.map((model) => (y ? { model, y } : { model }));
    variants = { 'facing=east': facing(0), 'facing=south': facing(90), 'facing=west': facing(180), 'facing=north': facing(270), 'facing=up': up.flatMap(turns) };
  } else {
    variants = { '': models(f.kind).flatMap(turns) };
  }
  write(`assets/${NS}/blockstates/${name}.json`, { variants });
  write(`assets/${NS}/items/${name}.json`, { model: { type: 'minecraft:model', model: `${NS}:block/${name}_${f.kind}_0` } });
  foliageCommon(name, f.leaf);
}

// The first version's foliage model: a leaf cube with fins reaching a few pixels past it.
const leafFace = (cullface) => ({ uv: [0, 0, 16, 16], texture: '#leaves', tintindex: 0, ...(cullface ? { cullface } : {}) });
const leafCube = { from: [0, 0, 0], to: [16, 16, 16], faces: Object.fromEntries(FACES.map((f) => [f, leafFace(f)])) };
const fin = (from, to, faces, rotation) => ({
  from, to, ...(rotation ? { rotation } : {}), shade_direction_override: 'up',
  faces: Object.fromEntries(faces.map((f) => [f, leafFace()])),
});
const spin = (axis, angle, origin = [8, 8, 8]) => ({ origin, axis, angle });
const LEGACY_SHAPES = {
  a: [leafCube,
    fin([8, -3, -3], [8, 19, 19], ['east', 'west'], spin('y', 22.5)),
    fin([-3, -3, 8], [19, 19, 8], ['north', 'south'], spin('y', 22.5)),
    fin([-3, 10, -3], [19, 10, 19], ['up', 'down'], spin('x', 22.5, [8, 10, 8]))],
  b: [leafCube,
    fin([8, -3, -3], [8, 19, 19], ['east', 'west'], spin('y', -22.5)),
    fin([-3, -3, 8], [19, 19, 8], ['north', 'south'], spin('y', -22.5)),
    fin([-3, 6, -3], [19, 6, 19], ['up', 'down'], spin('z', -22.5, [8, 6, 8]))],
};
for (const [shape, elements] of Object.entries(LEGACY_SHAPES)) {
  write(`assets/${NS}/models/block/template_foliage_cube_${shape}.json`, template(elements, { particle: '#leaves' }));
}
for (const f of LEGACY_FOLIAGE) {
  const name = `${f.leaf}_foliage`;
  const models = Object.keys(LEGACY_SHAPES).map((v) => {
    write(`assets/${NS}/models/block/${name}_${v}.json`,
      { parent: `${NS}:block/template_foliage_cube_${v}`, textures: { leaves: `minecraft:block/${f.texture}` } });
    return `${NS}:block/${name}_${v}`;
  });
  write(`assets/${NS}/blockstates/${name}.json`, { variants: { '': models.flatMap(turns) } });
  const itemModel = { type: 'minecraft:model', model: models[0] };
  if (f.tint !== undefined) itemModel.tints = [{ type: 'minecraft:constant', value: f.tint }];
  write(`assets/${NS}/items/${name}.json`, { model: itemModel });
  foliageCommon(name, f.leaf);
}

// Ground plants vanilla doesn't have, textures from tools/gen-textures.mjs. `kind`: tuft
// (three blade planes 60° apart), fronds (planes leaning out from the base), mound (five,
// for low shrubs), cross (two), low_tall (a tuft a block and a half tall, drawn whole by the
// lower of two blocks in one of three heights, _0 to _2, so a field of it varies and you see
// over it), tall_cross (two blocks: _bottom and _top textures), lily (a floating pad and a
// flower), upright_lily (a flower among leaves standing out of the water), gourd (a mound of vine leaves round a small block of the vanilla `fruit`'s own
// texture). `tinted` plants take the biome's grass colour; their `heads` (seed heads) are a
// second, untinted texture on the same planes. `food`: what it drops, [item, least, most]
// (and `extra`: [item, chance]), unless cut with shears, when it drops itself. `versions`: how
// many drawings it has (_0, _1...; a tall_cross's _0_bottom, _0_top...), the game picking one for
// each plant; `topless`: a tall_cross's versions one block high, with no _top. `planes`: the turns
// of a tall_cross's planes, three unless given.
const PLANTS = [
  { name: 'heather', title: 'Heather', kind: 'mound' },
  { name: 'cotton_grass', title: 'Cotton Grass', kind: 'tuft' },
  { name: 'meadow_grass', title: 'Meadow Grass', kind: 'tuft', tinted: true, heads: true },
  { name: 'golden_grass', title: 'Golden Grass', kind: 'tuft' },
  { name: 'bracken', title: 'Bracken', kind: 'fronds' },
  { name: 'dead_bracken', title: 'Dead Bracken', kind: 'fronds' },
  { name: 'sedge', title: 'Sedge', kind: 'tuft' },
  { name: 'lupine', title: 'Lupine', kind: 'cross' },
  { name: 'bilberry', title: 'Bilberry', kind: 'mound', food: ['minecraft:sweet_berries', 1, 2] },
  { name: 'tall_meadow_grass', title: 'Tall Meadow Grass', kind: 'low_tall', tinted: true, heads: true },
  { name: 'tall_golden_grass', title: 'Tall Golden Grass', kind: 'low_tall' },
  { name: 'reeds', title: 'Reeds', kind: 'tall_cross' },
  { name: 'water_lily', title: 'Water Lily', kind: 'lily' },
  // Desert plants (DesertPlantBlock): pads, a barrel, a cholla's branches, a flowering shrub,
  // and the ocotillo's whips two blocks tall.
  { name: 'prickly_pear', title: 'Prickly Pear', kind: 'pads' },
  { name: 'barrel_cactus', title: 'Barrel Cactus', kind: 'barrel' },
  { name: 'cholla', title: 'Cholla', kind: 'cross' },
  { name: 'brittlebush', title: 'Brittlebush', kind: 'mound' },
  { name: 'ocotillo', title: 'Ocotillo', kind: 'tall_cross' },
  // Our own in place of vanilla's (whose textures look like Minecraft beside ours): ferns,
  // field flowers; and more of the woods, meadows and wetlands.
  { name: 'lady_fern', title: 'Lady Fern', kind: 'fronds' },
  { name: 'ostrich_fern', title: 'Ostrich Fern', kind: 'low_tall' },
  { name: 'poppies', title: 'Field Poppies', kind: 'tuft' },
  { name: 'daisies', title: 'Oxeye Daisies', kind: 'tuft' },
  { name: 'cornflowers', title: 'Cornflowers', kind: 'tuft' },
  { name: 'buttercups', title: 'Buttercups', kind: 'tuft' },
  { name: 'wood_anemone', title: 'Wood Anemone', kind: 'tuft' },
  { name: 'rushes', title: 'Soft Rush', kind: 'tuft' },
  { name: 'cattails', title: 'Bulrush', kind: 'tall_cross' },
  { name: 'foxglove', title: 'Foxglove', kind: 'low_tall' },
  { name: 'sphagnum', title: 'Sphagnum Moss', kind: 'flat' },
  // Young conifers in the understory and on nurse logs (SeedlingBlock).
  { name: 'seedling', title: 'Conifer Seedling', kind: 'cross' },
  { name: 'bush', title: 'Bush', kind: 'mound' },
  // Moss in cushions on soil and rock, in place of vanilla's solid moss carpet (MossBlock).
  { name: 'moss', title: 'Moss', kind: 'flat' },
  // Wild food plants, where their crops grow wild: each drops vanilla's food or seeds to farm.
  { name: 'wild_carrot', title: 'Wild Carrot', kind: 'tuft', food: ['minecraft:carrot', 1, 2] },
  { name: 'wild_potato', title: 'Wild Potato', kind: 'mound', food: ['minecraft:potato', 1, 3], extra: [['minecraft:poisonous_potato', 0.02]] },
  { name: 'sea_beet', title: 'Sea Beet', kind: 'mound', food: ['minecraft:beetroot_seeds', 1, 2], extra: [['minecraft:beetroot', 0.3]] },
  { name: 'wild_wheat', title: 'Wild Wheat', kind: 'tuft', food: ['minecraft:wheat_seeds', 1, 2], extra: [['minecraft:wheat', 0.25]] },
  { name: 'wild_sugarcane', title: 'Wild Sugarcane', kind: 'tall_cross', food: ['minecraft:sugar_cane', 1, 2] },
  { name: 'pumpkin_vine', title: 'Pumpkin Vine', kind: 'gourd', fruit: 'pumpkin', food: ['minecraft:pumpkin', 1, 1] },
  { name: 'melon_vine', title: 'Melon Vine', kind: 'gourd', fruit: 'melon', food: ['minecraft:melon_slice', 3, 6] },
  // The floor of dry boreal forest and tundra.
  { name: 'reindeer_lichen', title: 'Reindeer Lichen', kind: 'mound' },
  { name: 'lingonberry', title: 'Lingonberry', kind: 'mound', food: ['minecraft:sweet_berries', 1, 3] },
  // Wild flowers and shrubs of the continents' own floras, their textures drawn by hand (art/).
  { name: 'moss_campion', title: 'Moss Campion', kind: 'mound', versions: 2 },
  { name: 'tall_bluebell', title: 'Tall Bluebell', kind: 'cross' },
  { name: 'fireweed', title: 'Fireweed', kind: 'tall_cross', planes: [45, 135] },
  { name: 'prickly_wild_rose', title: 'Prickly Wild Rose', kind: 'cross' },
  { name: 'squashberry', title: 'Squashberry', kind: 'mound' },
  { name: 'interrupted_clubmoss', title: 'Interrupted Clubmoss', kind: 'cross', versions: 2 },
  { name: 'arctic_dock', title: 'Arctic Dock', kind: 'tall_cross', versions: 2, topless: [0], planes: [45, 135] },
  { name: 'pagoda_buckwheat', title: 'Pagoda Buckwheat', kind: 'cross', versions: 2 },
  { name: 'burrobush', title: 'Burrobush', kind: 'mound' },
  { name: 'mojave_poppy', title: 'Mojave Poppy', kind: 'cross' },
  { name: 'chia', title: 'Chia', kind: 'tall_cross', planes: [45, 135] },
  { name: 'frost_mat', title: 'Frost Mat', kind: 'flat' },
  { name: 'panamint_mariposa_lily', title: 'Panamint Mariposa Lily', kind: 'cross' },
  { name: 'mule_fat', title: 'Mule Fat', kind: 'tall_cross', planes: [45, 135] },
  { name: 'yellow_water_lily', title: 'Yellow Water-Lily', kind: 'lily' },
  { name: 'spatterdock', title: 'Spatterdock', kind: 'upright_lily' },
  { name: 'woolly_cactus', title: 'Woolly Cactus', kind: 'cross', versions: 2 },
  { name: 'peacock_spikemoss', title: 'Peacock Spikemoss', kind: 'flat' },
  { name: 'white_beggarticks', title: 'White Beggarticks', kind: 'cross' },
  { name: 'mexican_ruellia', title: 'Mexican Ruellia', kind: 'cross', versions: 2 },
  { name: 'orange_osmanthus', title: 'Orange Osmanthus', kind: 'cross' },
  { name: 'sweet_olive', title: 'Sweet Olive', kind: 'cross' },
  { name: 'giant_milkweed', title: 'Giant Milkweed', kind: 'tall_cross', versions: 2, planes: [45, 135] },
  { name: 'spiny_zilla', title: 'Spiny Zilla', kind: 'mound' },
  { name: 'blue_crystalwort', title: 'Blue Crystalwort', kind: 'flat', versions: 3 },
  { name: 'bladder_dock', title: 'Bladder Dock', kind: 'cross' },
  { name: 'atractylis_aristata', title: 'Atractylis aristata', kind: 'mound' },
  { name: 'argel', title: 'Argel', kind: 'cross' },
  { name: 'desert_golden_daisy', title: 'Desert Golden Daisy', kind: 'mound' },
  { name: 'yarrow', title: 'Yarrow', kind: 'cross' },
  { name: 'common_dandelion', title: 'Common Dandelion', kind: 'cross' },
  { name: 'white_clover', title: 'White Clover', kind: 'cross' },
  { name: 'red_clover', title: 'Red Clover', kind: 'cross' },
  { name: 'perennial_cornflower', title: 'Perennial Cornflower', kind: 'cross' },
  { name: 'garlic_mustard', title: 'Garlic Mustard', kind: 'cross' },
  { name: 'ground_ivy', title: 'Ground Ivy', kind: 'flat' },
  { name: 'selfheal', title: 'Selfheal', kind: 'cross' },
  { name: 'chicory', title: 'Chicory', kind: 'tall_cross', planes: [45, 135] },
  { name: 'common_milkweed', title: 'Common Milkweed', kind: 'tall_cross', planes: [45, 135] },
  { name: 'yellow_and_white_monkeyflower', title: 'Yellow and White Monkeyflower', kind: 'cross' },
  { name: 'bread_and_cheese', title: 'Bread and Cheese', kind: 'cross' },
  { name: 'giant_sensitive_plant', title: 'Giant Sensitive Plant', kind: 'cross' },
  { name: 'colorado_four_oclock', title: "Colorado Four O'Clock", kind: 'mound' },
  { name: 'narrowleaf_four_oclock', title: "Narrowleaf Four O'Clock", kind: 'cross' },
  { name: 'slender_lobed_four_oclock', title: "Slender-Lobed Four O'Clock", kind: 'mound' },
  { name: 'viscid_four_oclock', title: "Viscid Four O'Clock", kind: 'cross' },
  { name: 'white_four_oclock', title: "White Four O'Clock", kind: 'cross' },
  { name: 'wild_four_oclock', title: "Wild Four O'Clock", kind: 'cross' },
  { name: 'white_adders_mouth', title: "White Adder's Mouth", kind: 'cross' },
  { name: 'nits_and_lice', title: 'Nits and Lice', kind: 'cross' },
  { name: 'purple_mouse_ears', title: 'Purple Mouse Ears', kind: 'cross' },
  { name: 'st_andrews_cross', title: "St. Andrew's Cross", kind: 'cross' },
  { name: 'northern_prickly_ash', title: 'Northern Prickly Ash', kind: 'tall_cross', planes: [45, 135] },
  { name: 'western_lily_of_the_valley', title: 'Western Lily of the Valley', kind: 'cross' },
  { name: 'european_lily_of_the_valley', title: 'European Lily of the Valley', kind: 'cross' },
  { name: 'red_seeded_dandelion', title: 'Red-Seeded Dandelion', kind: 'cross', versions: 2 },
];
const GRASS_ITEM_TINT = -7226023; // 0xFF91BD59, plains grass
const P = [8, 8, 8];
const bladePlanes = (yaws, tex, tint, offset = 0, h = 16) =>
  yaws.map((y) => plane(16, [8, h / 2, 8 + offset], [0, y, 0], { texture: tex, tint, origin: P, h }));
const PLANT_SHAPES = {
  tuft: (tex, tint, heads, h = 16) => [...bladePlanes([15, 75, 135], tex, tint, 0, h), ...(heads ? bladePlanes([15, 75, 135], heads, false, 0.2, h) : [])],
  cross: (tex) => bladePlanes([45, 135], tex, false),
  // Low shrubs: five planes leaning out a little around the middle, a rounded mound.
  mound: (tex) => [0, 72, 144, 216, 288].map((y) => plane(16, [8, 8, 8], [-12, y + 10, 0], { texture: tex, tint: false, origin: [8, 0, 8] })),
  fronds: (tex) => [0, 120, 240].map((y) => plane(16, [8, 8, 8], [-22, y + 20, 0], { texture: tex, tint: false, origin: [8, 0, 8] })),
  // A carpet lying on the ground (bog moss).
  flat: (tex) => [{ from: [0, 0.25, 0], to: [16, 0.25, 16], faces: { up: { uv: [0, 0, 16, 16], texture: tex }, down: { uv: [0, 16, 16, 0], texture: tex } } }],
  // Prickly pear: three planes of pads, leaning out a little.
  pads: (tex) => [0, 60, 120].map((y) => plane(16, [8, 8, 8], [-8, y + 15, 0], { texture: tex, tint: false, origin: [8, 0, 8] })),
  // A vine: low leaves round a fruit half a block across, a little off the middle.
  gourd: () => [
    ...[0, 72, 144, 216, 288].map((y) => plane(16, [8, 8, 8], [-30, y + 10, 0], { texture: '#blades', tint: false, origin: [8, 0, 8] })),
    { from: [5, 0, 3], to: [13, 8, 11], faces: { ...Object.fromEntries(SIDES.map((d) => [d, { uv: [0, 0, 16, 16], texture: '#fruit_side' }])), up: { uv: [0, 0, 16, 16], texture: '#fruit_top' } } },
  ],
  // Barrel cactus: a ribbed barrel with a domed, flowering top.
  barrel: () => [
    { from: [4, 0, 4], to: [12, 9, 12], faces: Object.fromEntries([...SIDES.map((d) => [d, { uv: [4, 7, 12, 16], texture: '#side' }]), ['up', { uv: [4, 4, 12, 12], texture: '#top' }], ['down', { uv: [4, 4, 12, 12], texture: '#top', cullface: 'down' }]]) },
    { from: [5, 9, 5], to: [11, 10.5, 11], faces: Object.fromEntries([...SIDES.map((d) => [d, { uv: [5, 5.5, 11, 7], texture: '#side' }]), ['up', { uv: [5, 5, 11, 11], texture: '#top' }]]) },
  ],
};
for (const p of PLANTS) {
  const tex = (suffix = '') => `${NS}:block/${p.name}${suffix}`;
  const model = (file, elements, textures) => {
    write(`assets/${NS}/models/block/${file}.json`, { parent: 'minecraft:block/block', ambientocclusion: false, textures, elements });
    return `${NS}:block/${file}`;
  };
  let variants, itemTexture = tex();
  if (p.kind === 'low_tall') {
    const whole = [0, 1, 2].map((v) => {
      const t = { blades: tex(`_${v}`), particle: tex(`_${v}`), ...(p.heads ? { heads: tex(`_heads_${v}`) } : {}) };
      return model(`${p.name}_${v}`, PLANT_SHAPES.tuft('#blades', !!p.tinted, p.heads && '#heads', 32), t);
    });
    variants = { 'half=lower': whole.flatMap(turns), 'half=upper': { model: model(`${p.name}_upper`, [], { particle: tex('_1') }) } };
    itemTexture = tex('_icon');
  } else if (p.kind === 'tall_cross') {
    const versions = p.versions ? Array.from({ length: p.versions }, (_, v) => `_${v}`) : [''];
    const half = (h) => versions.map((v, i) => (h === 'top' && p.topless?.includes(i)
      ? model(`${p.name}${v}_top`, [], { particle: tex(`${v}_bottom`) })
      : model(`${p.name}${v}_${h}`, bladePlanes(p.planes ?? [40, 130, 85], '#blades', false), { blades: tex(`${v}_${h}`), particle: tex(`${v}_${h}`) })));
    variants = { 'half=lower': half('bottom').flatMap(turns), 'half=upper': half('top').flatMap(turns) };
    itemTexture = tex(p.topless?.includes(0) ? '_0_bottom' : `${versions[0]}_top`);
  } else if (p.kind === 'lily') {
    const pad = { from: [0, 0.25, 0], to: [16, 0.25, 16], faces: { up: { uv: [0, 0, 16, 16], texture: '#pad' }, down: { uv: [0, 16, 16, 0], texture: '#pad' } } };
    const flower = [45, 135].map((y) => plane(10, [8, 5.25, 8], [0, y, 0], { texture: '#flower', tint: false }));
    variants = { '': turns(model(p.name, [pad, ...flower], { pad: tex('_pad'), flower: tex('_flower'), particle: tex('_pad') })) };
    itemTexture = tex('_pad');
  } else if (p.kind === 'upright_lily') {
    const leaves = bladePlanes([15, 75, 135], '#leaves', false);
    const flower = [45, 135].map((y) => plane(16, [8, 8, 8], [0, y, 0], { texture: '#flower', tint: false }));
    variants = { '': turns(model(p.name, [...leaves, ...flower], { leaves: tex('_leaves'), flower: tex('_flower'), particle: tex('_leaves') })) };
    itemTexture = tex('_leaves');
  } else {
    if (p.kind === 'barrel') {
      variants = { '': turns(model(p.name, PLANT_SHAPES.barrel(), { side: tex('_side'), top: tex('_top'), particle: tex('_side') })) };
      itemTexture = tex('_side');
    } else if (p.kind === 'gourd') {
      const fruit = { fruit_side: `minecraft:block/${p.fruit}_side`, fruit_top: `minecraft:block/${p.fruit}_top` };
      variants = { '': turns(model(p.name, PLANT_SHAPES.gourd(), { blades: tex(), particle: tex(), ...fruit })) };
    } else if (p.versions) {
      const each = Array.from({ length: p.versions }, (_, v) => model(`${p.name}_${v}`, PLANT_SHAPES[p.kind]('#blades', false), { blades: tex(`_${v}`), particle: tex(`_${v}`) }));
      variants = { '': each.flatMap(turns) };
      itemTexture = tex('_0');
    } else {
      const els = PLANT_SHAPES[p.kind]('#blades', !!p.tinted, p.heads && '#heads');
      variants = { '': turns(model(p.name, els, { blades: tex(), particle: tex(), ...(p.heads ? { heads: tex('_heads') } : {}) })) };
    }
  }
  write(`assets/${NS}/blockstates/${p.name}.json`, { variants });
  write(`assets/${NS}/models/item/${p.name}.json`, { parent: 'minecraft:item/generated', textures: { layer0: itemTexture } });
  const item = { type: 'minecraft:model', model: `${NS}:item/${p.name}` };
  if (p.tinted) item.tints = [{ type: 'minecraft:constant', value: GRASS_ITEM_TINT }];
  write(`assets/${NS}/items/${p.name}.json`, { model: item });
  const drop = { type: 'minecraft:item', name: `${NS}:${p.name}` };
  // Two-block plants drop from their lower half only, as vanilla's do.
  const lower = { type: 'minecraft:match_block', blocks: `${NS}:${p.name}`, state: { half: 'lower' } };
  const condition = p.kind.includes('tall')
    ? { type: 'minecraft:all_of', terms: [{ type: 'minecraft:survives_explosion' }, lower] }
    : { type: 'minecraft:survives_explosion' };
  let pools = [{ condition, entries: [drop], rolls: 1 }];
  if (p.food) {
    // Itself to shears; else its food, and now and then something more.
    const [item, min, max] = p.food;
    const count = min === max ? [] : [{ type: 'minecraft:set_count', count: { type: 'minecraft:uniform', min, max } }];
    const notSheared = { type: 'minecraft:inverted', term: 'minecraft:tool/can_shear' };
    const when = (...terms) => {
      const all = [...terms, ...(p.kind.includes('tall') ? [lower] : [])];
      return all.length === 0 ? undefined : all.length === 1 ? all[0] : { type: 'minecraft:all_of', terms: all };
    };
    pools = [{
      condition: when(),
      entries: [{
        type: 'minecraft:alternatives',
        children: [
          { ...drop, condition: 'minecraft:tool/can_shear' },
          { type: 'minecraft:item', name: item, modifier: [...count, { type: 'minecraft:explosion_decay' }] },
        ],
      }],
      rolls: 1,
    }, ...(p.extra ?? []).map(([extra, chance]) => ({
      condition: when(notSheared, { type: 'minecraft:random_chance', chance }),
      entries: [{ type: 'minecraft:item', name: extra, modifier: [{ type: 'minecraft:explosion_decay' }] }],
      rolls: 1,
    }))];
  }
  write(`data/${NS}/loot_table/blocks/${p.name}.json`, {
    type: 'minecraft:block',
    pools,
    random_sequence: `${NS}:blocks/${p.name}`,
  });
  if (!p.kind.endsWith('lily')) for (const tag of ['replaceable', 'replaceable_by_trees']) (tags[tag] ??= []).push(p.name);
  lang[`block.${NS}.${p.name}`] = p.title;
}

// Saguaro (SaguaroBlock): a ribbed column, a trunk 10 px across or an arm (`thin`) 8 px,
// joined through any face. Multipart: the lower half (down to the block below, from the ground,
// or from an elbow's underside), the upper half (up to the block above, or to a rounded top),
// and an arm out through each joined side, its ribs running along it.
{
  const name = 'saguaro';
  const side = (rot) => ({ texture: '#side', ...(rot ? { rotation: 90 } : {}) });
  const box = (from, to, faces) => ({ from, to, faces });
  const parts = [];
  const add = (when, file, elements) => {
    write(`assets/${NS}/models/block/${file}.json`, { parent: 'minecraft:block/block', ambientocclusion: false, textures: { side: `${NS}:block/saguaro`, top: `${NS}:block/saguaro_top`, particle: `${NS}:block/saguaro` }, elements });
    parts.push({ when, apply: { model: `${NS}:block/${file}` } });
  };
  const sides = (extra = {}) => Object.fromEntries(SIDES.map((d) => [d, { ...side(false), ...extra }]));
  const H = ['north', 'east', 'south', 'west'];
  for (const thin of [false, true]) {
    const t = thin ? 4 : 5, a = 4, k = thin ? 'thin' : 'thick', T = String(thin);
    const lo = 8 - t, hi = 8 + t;
    add({ thin: T, down: 'true' }, `saguaro_${k}_lower`, [box([lo, 0, lo], [hi, 8, hi], sides())]);
    add({ thin: T, down: 'false', north: 'false', east: 'false', south: 'false', west: 'false' }, `saguaro_${k}_base`,
      [box([lo, 0, lo], [hi, 8, hi], { ...sides(), down: { texture: '#top', cullface: 'down' } })]);
    add({ OR: H.map((d) => ({ thin: T, down: 'false', [d]: 'true' })) }, `saguaro_${k}_elbow`,
      [box([lo, 8 - a, lo], [hi, 8, hi], { ...sides(), down: { texture: '#top' } })]);
    add({ thin: T, up: 'true' }, `saguaro_${k}_upper`, [box([lo, 8, lo], [hi, 16, hi], sides())]);
    add({ thin: T, up: 'false' }, `saguaro_${k}_top`, [
      box([lo, 8, lo], [hi, 14, hi], { ...sides(), up: { texture: '#top' } }),
      box([lo + 1, 14, lo + 1], [hi - 1, 15, hi - 1], { ...sides(), up: { texture: '#top' } }),
    ]);
    // Arms: ribs along the arm, so the faces whose texture would run across it are turned.
    const arms = {
      north: box([8 - a, 8 - a, 0], [8 + a, 8 + a, lo], { up: side(false), down: side(false), east: side(true), west: side(true) }),
      south: box([8 - a, 8 - a, hi], [8 + a, 8 + a, 16], { up: side(false), down: side(false), east: side(true), west: side(true) }),
      west: box([0, 8 - a, 8 - a], [lo, 8 + a, 8 + a], { up: side(true), down: side(true), north: side(true), south: side(true) }),
      east: box([hi, 8 - a, 8 - a], [16, 8 + a, 8 + a], { up: side(true), down: side(true), north: side(true), south: side(true) }),
    };
    for (const d of H) add({ thin: T, [d]: 'true' }, `saguaro_${k}_${d}`, [arms[d]]);
  }
  write(`assets/${NS}/blockstates/${name}.json`, { multipart: parts });
  write(`assets/${NS}/models/item/${name}.json`, { parent: 'minecraft:item/generated', textures: { layer0: `${NS}:block/saguaro_item` } });
  write(`assets/${NS}/items/${name}.json`, { model: { type: 'minecraft:model', model: `${NS}:item/${name}` } });
  // Its loot (itself, and now and then a seedling) is with the saplings, below.
  lang[`block.${NS}.${name}`] = 'Saguaro';
}

// Saplings: one per species, the generator's grown trees placed when they grow (TreeSaplingBlock,
// tree_library/). Two stages, one model, as vanilla's; the saguaro's is a seedling.
const itemTags = { saplings: [] };
for (const s of SPECIES) {
  const name = `${s.id}_sapling`;
  const model = `${NS}:block/${name}`;
  write(`assets/${NS}/models/block/${name}.json`, { parent: 'minecraft:block/cross', textures: { cross: model } });
  write(`assets/${NS}/blockstates/${name}.json`, { variants: { 'stage=0': { model }, 'stage=1': { model } } });
  write(`assets/${NS}/models/item/${name}.json`, { parent: 'minecraft:item/generated', textures: { layer0: model } });
  write(`assets/${NS}/items/${name}.json`, { model: { type: 'minecraft:model', model: `${NS}:item/${name}` } });
  write(`data/${NS}/loot_table/blocks/${name}.json`, {
    type: 'minecraft:block',
    pools: [{ condition: { type: 'minecraft:survives_explosion' }, entries: [{ type: 'minecraft:item', name: `${NS}:${name}` }], rolls: 1 }],
    random_sequence: `${NS}:blocks/${name}`,
  });
  (tags.saplings ??= []).push(name);
  itemTags.saplings.push(name);
  lang[`block.${NS}.${name}`] = s.form === 'cactus' ? `${s.name} Seedling` : `${s.name} Sapling`;
}
// A broken saguaro now and then leaves a seedling.
write(`data/${NS}/loot_table/blocks/saguaro.json`, {
  type: 'minecraft:block',
  pools: [
    { condition: { type: 'minecraft:survives_explosion' }, entries: [{ type: 'minecraft:item', name: `${NS}:saguaro` }], rolls: 1 },
    { condition: { type: 'minecraft:random_chance', chance: 0.1 }, entries: [{ type: 'minecraft:item', name: `${NS}:saguaro_sapling` }], rolls: 1 },
  ],
  random_sequence: `${NS}:blocks/saguaro`,
});

for (const [tag, names] of Object.entries(tags)) {
  write(`data/minecraft/tags/block/${tag}.json`, { values: names.map((n) => `${NS}:${n}`) });
}
for (const [tag, names] of Object.entries(itemTags)) {
  write(`data/minecraft/tags/item/${tag}.json`, { values: names.map((n) => `${NS}:${n}`) });
}
// The world of continents (dev.terraintool.world): a world type on the create-world screen whose
// overworld the generator makes, in a dimension like vanilla's overworld (26.3) but 1088 blocks
// tall (Y -64 to 1024: the generator's mountains reach far above vanilla's build limit); the
// nether and end are vanilla's.
write(`data/${NS}/dimension_type/overworld.json`, {
  "ambient_light": 0,
  "attributes": {
    "minecraft:audio/ambient_sounds": {
      "mood": {
        "block_search_extent": 8,
        "offset": 2,
        "sound": "minecraft:ambient.cave",
        "tick_delay": 6000
      }
    },
    "minecraft:audio/background_music": {
      "creative": {
        "max_delay": 24000,
        "min_delay": 12000,
        "sound": "minecraft:music.creative"
      },
      "default": {
        "max_delay": 24000,
        "min_delay": 12000,
        "sound": "minecraft:music.game"
      }
    },
    "minecraft:gameplay/bed_rule": {
      "can_set_spawn": "always",
      "can_sleep": "when_dark",
      "error_message": {
        "translate": "block.minecraft.bed.no_sleep"
      }
    },
    "minecraft:gameplay/nether_portal_spawns_piglin": true,
    "minecraft:gameplay/respawn_anchor_works": false,
    "minecraft:gameplay/straw_bed_rule": {
      "can_set_spawn": "never",
      "can_sleep": "when_dark",
      "destroy_on_leave": true,
      "error_message": {
        "translate": "block.minecraft.bed.no_sleep"
      }
    },
    "minecraft:visual/ambient_light_color": "#0a0a0a",
    "minecraft:visual/cloud_color": "#ccffffff",
    "minecraft:visual/cloud_height": 192.33,
    "minecraft:visual/fog_color": "#c0d8ff",
    "minecraft:visual/sky_color": "#78a7ff"
  },
  "coordinate_scale": 1,
  "default_clock": "minecraft:overworld",
  "has_ceiling": false,
  "has_ender_dragon_fight": false,
  "has_skylight": true,
  "height": 1088,
  "infiniburn": "#minecraft:infiniburn_overworld",
  "logical_height": 1088,
  "min_y": -64,
  "monster_spawn_block_light_limit": 0,
  "monster_spawn_light_level": {
    "type": "minecraft:uniform",
    "max_inclusive": 7,
    "min_inclusive": 0
  },
  "timelines": "#minecraft:in_overworld"
});
write(`data/${NS}/worldgen/world_preset/continents.json`, {
  dimensions: {
    'minecraft:overworld': { type: `${NS}:overworld`, generator: { type: `${NS}:continents`, biome_source: { type: `${NS}:continents` } } },
    'minecraft:the_end': { type: 'minecraft:the_end', generator: { type: 'minecraft:noise', biome_source: { type: 'minecraft:the_end' }, settings: 'minecraft:end' } },
    'minecraft:the_nether': { type: 'minecraft:the_nether', generator: { type: 'minecraft:noise', biome_source: { type: 'minecraft:multi_noise', preset: 'minecraft:nether' }, settings: 'minecraft:nether' } },
  },
});
write('data/minecraft/tags/worldgen/world_preset/normal.json', { replace: false, values: [`${NS}:continents`] });

// The mod's own animals (fauna/fauna.json, the built ones): their names and drops, and the
// catalogue itself, which the mod reads to register them (Wildlife.java).
const FAUNA = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'fauna', 'fauna.json'), 'utf8'));
write(`assets/${NS}/fauna.json`, FAUNA);
// The ground plants (plants/plants.json): ids and names, for the Customize screen's plants of a
// continent.
const GROUND_PLANTS = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'plants', 'plants.json'), 'utf8'));
write(`assets/${NS}/plants.json`, GROUND_PLANTS.map(p => ({ id: p.id, name: p.name, block: p.block, ...(p.vanilla ? { vanilla: p.vanilla } : {}) })));
// The body plans of the animals with no vanilla body to borrow (BodyPlanModel.java).
write(`assets/${NS}/bodies.json`, JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'fauna', 'bodies.json'), 'utf8')));
const looting = { type: 'minecraft:enchanted_count_increase', count: { type: 'minecraft:uniform', min: 0.0, max: 1.0 }, enchantment: 'minecraft:looting' };
// Cooked if it dies burning or to a fire-aspect weapon, as vanilla's meat is.
const smelt = {
  type: 'minecraft:furnace_smelt',
  condition: {
    type: 'minecraft:any_of',
    terms: [
      { type: 'minecraft:entity_properties', entity: 'this', predicate: { 'minecraft:flags': { is_on_fire: true } } },
      { type: 'minecraft:entity_properties', entity: 'direct_attacker', predicate: { 'minecraft:equipment': { mainhand: { predicates: { 'minecraft:enchantments': [{ enchantments: '#minecraft:smelts_loot' }] } } } } },
    ],
  },
};
for (const a of FAUNA.filter((a) => a.built)) {
  lang[`entity.${NS}.${a.id}`] = a.name;
  write(`data/${NS}/loot_table/entities/${a.id}.json`, {
    type: 'minecraft:entity',
    pools: a.loot.map(([item, min, max, cooks]) => ({
      rolls: 1,
      entries: [{ type: 'minecraft:item', name: item, modifier: [{ type: 'minecraft:set_count', count: { type: 'minecraft:uniform', min, max } }, ...(cooks ? [smelt] : []), looting] }],
    })),
    random_sequence: `${NS}:entities/${a.id}`,
  });
}

// Each animal's own sounds: its body's vanilla calls at a pitch of its own (the bigger the
// animal, the deeper), as events of its own (entity.<id>.ambient, .hurt, .death) that the mod
// plays (Wildlife.sound). Some kinds borrow another animal's voice.
const VOICES = {
  polar_bear: ['entity.polar_bear.ambient', 'entity.polar_bear.hurt', 'entity.polar_bear.death', 1.0],
  pig: ['entity.pig.ambient', 'entity.pig.hurt', 'entity.pig.death', 1.0],
  ocelot: ['entity.ocelot.ambient', 'entity.ocelot.hurt', 'entity.ocelot.death', 1.0],
  wolf: ['entity.wolf.ambient', 'entity.wolf.hurt', 'entity.wolf.death', 1.0],
  goat: ['entity.goat.ambient', 'entity.goat.hurt', 'entity.goat.death', 1.0],
  cow: ['entity.cow.ambient', 'entity.cow.hurt', 'entity.cow.death', 1.0],
  chicken: ['entity.chicken.ambient', 'entity.chicken.hurt', 'entity.chicken.death', 1.0],
  deer: ['entity.goat.ambient', 'entity.goat.hurt', 'entity.goat.death', 1.1],
  crocodilian: ['entity.turtle.ambient_land', 'entity.turtle.hurt', 'entity.turtle.death', 0.6],
  ape: ['entity.panda.ambient', 'entity.panda.hurt', 'entity.panda.death', 1.0],
  pinniped: ['entity.dolphin.ambient', 'entity.dolphin.hurt', 'entity.dolphin.death', 0.7],
  wader: ['entity.parrot.ambient', 'entity.parrot.hurt', 'entity.parrot.death', 0.8],
  elephant: ['entity.ravager.ambient', 'entity.ravager.hurt', 'entity.ravager.death', 1.2],
  shark: ['entity.cod.ambient', 'entity.cod.hurt', 'entity.cod.death', 0.6],
  ray: ['entity.cod.ambient', 'entity.cod.hurt', 'entity.cod.death', 0.8],
  snake: ['entity.cat.hiss', 'entity.cat.hiss', 'entity.silverfish.death', 1.3],
  lizard: ['entity.silverfish.ambient', 'entity.silverfish.hurt', 'entity.silverfish.death', 1.4],
  beaver: ['entity.rabbit.ambient', 'entity.rabbit.hurt', 'entity.rabbit.death', 0.7],
  raptor: ['entity.parrot.ambient', 'entity.parrot.hurt', 'entity.parrot.death', 0.75],
  songbird: ['entity.parrot.ambient', 'entity.parrot.hurt', 'entity.parrot.death', 1.5],
};
// Some take another's voice: the bears that roar deeper, a turkey's gobble, the big hogs.
const OWN_VOICE = {
  wild_boar: 'entity.pig_big', red_river_hog: 'entity.pig_big', javelina: 'entity.pig_mini', polynesian_pig: 'entity.pig_mini',
  coyote: 'entity.wolf_puglin', golden_jackal: 'entity.wolf_puglin', wild_turkey: 'entity.chicken_picky', muskox: 'entity.cow_moody', yak: 'entity.cow_moody',
  cougar: 'entity.wolf_grumpy', leopard: 'entity.wolf_grumpy', snow_leopard: 'entity.wolf_grumpy', gorilla: 'entity.ravager',
};
const sounds = {};
for (const a of FAUNA.filter((a) => a.built)) {
  const [amb, hurt, death, base] = VOICES[a.base] ?? VOICES.cow;
  const own = OWN_VOICE[a.id];
  const pitch = Math.round(Math.min(1.7, Math.max(0.5, base / Math.sqrt(a.scale ?? 1))) * 100) / 100;
  const events = own ? [`${own}.ambient`, `${own}.hurt`, `${own}.death`] : [amb, hurt, death];
  ['ambient', 'hurt', 'death'].forEach((kind, i) => {
    sounds[`entity.${a.id}.${kind}`] = { sounds: [{ name: `minecraft:${events[i]}`, type: 'event', pitch }] };
  });
  // Its spawn egg (painted by tools/fauna_textures.py).
  lang[`item.${NS}.${a.id}_spawn_egg`] = `${a.name} Spawn Egg`;
  write(`assets/${NS}/items/${a.id}_spawn_egg.json`, { model: { type: 'minecraft:model', model: `${NS}:item/${a.id}_spawn_egg` } });
  write(`assets/${NS}/models/item/${a.id}_spawn_egg.json`, { parent: 'minecraft:item/generated', textures: { layer0: `${NS}:item/${a.id}_spawn_egg` } });
}
write(`assets/${NS}/sounds.json`, sounds);

// The world type on the create-world screen (data/terraintool/worldgen/world_preset/continents.json).
lang[`generator.${NS}.continents`] = "Sprez's Realistic Terrain Generator";
write(`assets/${NS}/lang/en_us.json`, lang);
// Renamed blocks leave nothing behind: what it wrote last time and didn't now is taken out.
written.finish();
console.log(`wrote ${written.size} files: ${LAYERS.length} layer blocks, ${WOODS.length} branches, ${FOLIAGE.length + LEGACY_FOLIAGE.length} foliage blocks, ${PLANTS.length} plants`);
