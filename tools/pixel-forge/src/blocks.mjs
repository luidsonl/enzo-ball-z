import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Canvas, encodePng } from './png.mjs';
import { P } from './palette.mjs';
import {
  createStats,
  fingerprint,
  loadCache,
  saveCache,
  scopeCached,
  updateScopeCache,
  writeBufferIfChanged,
  writeJsonIfChanged,
} from './cache.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../../..');
// New-system modular block assets. Legacy assets/sprites/* is not used.
export const GENERATED_DIR = join(ROOT, 'assets/blocks/generated');
export const RUNTIME_TILES_PATH = join(ROOT, 'assets/blocks/tiles.png');
export const MANIFEST_PATH = join(ROOT, 'assets/blocks/tiles.manifest.json');
export const CORE_BLOCKS_PATH = join(ROOT, 'assets/definitions/generated/blocks.json');

export const TILE_CELL = 16;

// Visual/render specs keyed by authoritative block id (contract comes from core export).
const RENDER_SPECS = {
  empty: { sheet: 'tiles', frames: [] },
  ground: { sheet: 'tiles', frames: [0, 1], note: 'top/fill selected by renderer' },
  block: { sheet: 'tiles', frames: [2] },
  platform: { sheet: 'tiles', frames: [3] },
  crate: {
    sheet: 'tiles',
    states: { intact: 4, damaged_1: 5, damaged_2: 6, broken: null },
    note: 'broken removes the tile (empty); state chosen from block damage',
  },
  flag_bottom: { sheet: 'tiles', frames: [7], note: '2-tile goal flag marker (bottom/pole)' },
  flag_top: { sheet: 'tiles', frames: [8], note: '2-tile goal flag marker (top/banner)' },
  breakable_stone: { sheet: 'tiles', states: { intact: 9, damaged_1: 10, damaged_2: 11, broken: null }, note: 'destructible stone; state chosen from block damage' },
  water: { sheet: 'tiles', frames: [12, 13, 14, 15, 16, 17, 18, 19], note: 'fluid swim volume (animated top/fill frames selected by renderer)' },
  ladder: { sheet: 'tiles', frames: [20], note: 'climbable ladder block' },
};

function fallbackContract() {
  return {
    source: 'fallback',
    blocks: [
      { id: 'empty', symbol: '.', collision: 'passable', resistance: 'None', special: 'none', render: 'empty' },
      { id: 'ground', symbol: '#', collision: 'solid', resistance: 'Unbreakable', special: 'none', render: 'ground' },
      { id: 'block', symbol: 'B', collision: 'solid', resistance: 'Unbreakable', special: 'none', render: 'block' },
      { id: 'platform', symbol: '=', collision: 'platform', resistance: 'None', special: 'none', render: 'platform' },
      { id: 'crate', symbol: 'D', collision: 'solid', resistance: 'Hits(3)', special: 'destructible', render: 'crate' },
    ],
  };
}

export function loadCoreBlockContract() {
  try {
    if (existsSync(CORE_BLOCKS_PATH)) return JSON.parse(readFileSync(CORE_BLOCKS_PATH, 'utf8'));
  } catch {}
  return fallbackContract();
}

export function getBlockDefs() {
  const contract = loadCoreBlockContract();
  return contract.blocks.map((b) => ({
    ...b,
    core: { collision: b.collision, resistance: b.resistance, special: b.special },
    render: RENDER_SPECS[b.id] || { sheet: 'tiles', frames: [] },
  }));
}

export const BLOCK_DEFS = getBlockDefs();

export const TILE_FRAMES = {
  GROUND_TOP: 0,
  GROUND_FILL: 1,
  BLOCK: 2,
  PLATFORM: 3,
  CRATE: 4,
  CRATE_DAMAGED_1: 5,
  CRATE_DAMAGED_2: 6,
  FLAG_BOTTOM: 7,
  FLAG_TOP: 8,
  BREAKABLE_STONE: 9,
  BREAKABLE_STONE_DAMAGED_1: 10,
  BREAKABLE_STONE_DAMAGED_2: 11,
  WATER_TOP_0: 12,
  WATER_TOP_1: 13,
  WATER_TOP_2: 14,
  WATER_TOP_3: 15,
  WATER_FILL_0: 16,
  WATER_FILL_1: 17,
  WATER_FILL_2: 18,
  WATER_FILL_3: 19,
  LADDER: 20,
};

function drawGroundTop(canvas, ox) {
  canvas.rect(ox, 0, 16, 16, P.dirt);
  canvas.rect(ox, 3, 16, 13, P.dirt);
  canvas.rect(ox, 0, 16, 2, P.grassLight);
  canvas.rect(ox, 2, 16, 2, P.grass);
  canvas.rect(ox, 4, 16, 1, P.grassDark);
  [1, 4, 7, 10, 13].forEach((x, i) => {
    canvas.set(ox + x, 0, P.grassLight);
    if (i % 2 === 0) canvas.set(ox + x, -1, P.grassLight);
  });
  canvas.rect(ox + 2, 7, 2, 1, P.dirtLight);
  canvas.rect(ox + 9, 10, 3, 1, P.dirtLight);
  canvas.rect(ox + 12, 6, 1, 2, P.dirtDark);
  canvas.rect(ox + 4, 12, 2, 2, P.dirtDark);
  canvas.set(ox + 7, 9, P.dirtLight);
}
function drawGroundFill(canvas, ox) {
  canvas.rect(ox, 0, 16, 16, P.dirt);
  canvas.rect(ox, 0, 16, 1, P.dirtDark);
  canvas.rect(ox + 2, 3, 3, 1, P.dirtLight);
  canvas.rect(ox + 9, 5, 2, 2, P.dirtDark);
  canvas.rect(ox + 5, 9, 3, 1, P.dirtLight);
  canvas.rect(ox + 12, 12, 2, 1, P.dirtDark);
  canvas.set(ox + 1, 13, P.dirtLight);
  canvas.set(ox + 8, 14, P.dirtDark);
}
function drawBlock(canvas, ox) {
  canvas.rect(ox, 0, 16, 16, P.stoneDark);
  canvas.rect(ox + 1, 1, 14, 14, P.stone);
  canvas.rect(ox + 1, 1, 14, 2, P.stoneLight);
  canvas.rect(ox + 1, 1, 2, 14, P.stoneLight);
  canvas.rect(ox + 1, 13, 14, 2, P.stoneDark);
  canvas.rect(ox + 13, 1, 2, 14, P.stoneDark);
  canvas.rect(ox + 4, 5, 2, 1, P.stoneDark);
  canvas.rect(ox + 9, 4, 1, 3, P.stoneDark);
  canvas.rect(ox + 7, 9, 4, 1, P.stoneDark);
  canvas.rect(ox + 5, 10, 1, 2, P.stoneDark);
  canvas.rect(ox + 11, 11, 2, 1, P.stoneLight);
}
function drawPlatform(canvas, ox) {
  canvas.rect(ox, 0, 16, 16, P.woodDark);
  canvas.rect(ox + 1, 1, 14, 5, P.wood);
  canvas.rect(ox + 1, 7, 14, 7, P.wood);
  canvas.rect(ox + 1, 1, 14, 1, P.woodLight);
  canvas.rect(ox + 1, 7, 14, 1, P.woodLight);
  canvas.rect(ox + 4, 2, 1, 5, P.woodDark);
  canvas.rect(ox + 11, 2, 1, 5, P.woodDark);
  canvas.rect(ox + 7, 8, 1, 6, P.woodDark);
  canvas.set(ox + 2, 3, P.woodDark);
  canvas.set(ox + 13, 9, P.woodDark);
  canvas.set(ox + 13, 4, P.woodLight);
  canvas.set(ox + 3, 11, P.woodLight);
}
function drawCrate(canvas, ox, damage = 0) {
  canvas.rect(ox, 0, 16, 16, P.crateEdge);
  canvas.rect(ox + 1, 1, 14, 14, P.crate);
  canvas.rect(ox + 1, 1, 14, 2, P.crateLight);
  canvas.rect(ox + 1, 1, 2, 14, P.crateLight);
  canvas.rect(ox + 1, 13, 14, 2, P.crateDark);
  canvas.rect(ox + 13, 1, 2, 14, P.crateDark);
  canvas.rect(ox + 2, 7, 12, 2, P.crateDark);
  canvas.rect(ox + 7, 2, 2, 12, P.crateDark);
  canvas.rect(ox + 2, 7, 12, 1, P.crateEdge);
  canvas.rect(ox + 7, 2, 1, 12, P.crateEdge);
  for (const [x, y] of [[3, 3], [12, 3], [3, 12], [12, 12], [7, 7], [8, 8]]) canvas.set(ox + x, y, P.gold);
  canvas.rect(ox + 4, 4, 2, 1, P.crateLight);
  canvas.rect(ox + 10, 10, 2, 1, P.crateDark);
  const cracks = [
    [[4, 4], [6, 6], [7, 5]],
    [[11, 4], [10, 6], [9, 8]],
    [[4, 11], [6, 10], [8, 9]],
    [[11, 11], [10, 10], [9, 11]],
    [[8, 4], [8, 6]],
    [[5, 8], [7, 8]],
  ];
  if (damage >= 1)
    for (let i = 0; i < Math.min(damage * 2, cracks.length); i++)
      for (const [x, y] of cracks[i]) canvas.set(ox + x, y, i % 2 ? P.crackLight : P.crack);
  if (damage >= 2) {
    canvas.rect(ox + 5, 5, 2, 2, P.crateDark);
    canvas.set(ox + 10, 5, P.crateEdge);
  }
}


function drawFlagBottom(canvas, ox) {
  // transparent base feel: leave mostly empty, draw pole/base
  canvas.rect(ox + 6, 0, 3, 16, '#8a6a3a');
  canvas.rect(ox + 7, 0, 1, 16, '#b89258');
  canvas.rect(ox + 4, 13, 7, 3, '#6f5533');
  canvas.rect(ox + 5, 14, 5, 1, '#8a6a3a');
}
function drawFlagTop(canvas, ox) {
  canvas.rect(ox + 6, 0, 3, 16, '#8a6a3a');
  canvas.rect(ox + 7, 0, 1, 16, '#b89258');
  // banner
  canvas.rect(ox + 8, 2, 7, 8, P.gold);
  canvas.rect(ox + 9, 3, 5, 6, '#ffd84d');
  canvas.rect(ox + 10, 4, 3, 4, '#fff3a8');
  canvas.set(ox + 14, 3, '#e7b63a');
  canvas.set(ox + 14, 8, '#e7b63a');
}


function drawBreakableStone(canvas, ox, damage = 0) {
  canvas.rect(ox,0,16,16,P.stoneDark);
  canvas.rect(ox+1,1,14,14,P.stone);
  canvas.rect(ox+1,1,14,2,P.stoneLight);
  canvas.rect(ox+1,1,2,14,P.stoneLight);
  canvas.rect(ox+1,13,14,2,P.stoneDark);
  canvas.rect(ox+13,1,2,14,P.stoneDark);
  canvas.rect(ox+4,5,3,1,P.stoneDark); canvas.rect(ox+9,4,1,3,P.stoneDark);
  canvas.rect(ox+6,9,4,1,P.stoneDark); canvas.rect(ox+3,10,2,1,P.stoneLight);
  canvas.rect(ox+10,11,2,1,P.stoneLight);
  const cracks = [[[5,4],[6,6],[7,5]],[[10,5],[9,7],[8,8]],[[4,11],[6,10],[8,9]],[[11,11],[10,10],[9,11]],[[8,4],[8,6]]];
  if (damage >= 1) for (let i=0;i<Math.min(damage*2,cracks.length);i++) for (const [x,y] of cracks[i]) canvas.set(ox+x,y,i%2?P.crackLight:P.crack);
  if (damage >= 2) { canvas.rect(ox+5,6,2,2,P.stoneDark); canvas.set(ox+11,6,P.crack); }
}

function drawWater(canvas, ox, surface = true, phase = 0) {
  // Semi-transparent water body with lighter surface ripples.
  for (let y = 0; y < 16; y += 1) {
    for (let x = 0; x < 16; x += 1) {
      const top = surface && y < 4;
      const a = top ? 0x99 : 0x77;
      const b = top ? 0xcc : 0xaa;
      const g = top ? 0xa8 : 0x86;
      canvas.set(ox + x, y, [0x3a, g, b, a]);
    }
  }
  const shift = phase % 16;
  if (surface) {
    // surface highlight
    canvas.rect(ox, 1, 16, 1, [0xb8, 0xe8, 0xff, 0xdd]);
    const r1 = (1 + shift) % 16;
    const r2 = (8 + shift) % 16;
    canvas.rect(ox + r1, 2, Math.min(4, 16 - r1), 1, [0x8f, 0xd8, 0xff, 0xcc]);
    if (r1 > 12) canvas.rect(ox, 2, 4 - (16 - r1), 1, [0x8f, 0xd8, 0xff, 0xcc]);
    canvas.rect(ox + r2, 2, Math.min(4, 16 - r2), 1, [0x8f, 0xd8, 0xff, 0xcc]);
    if (r2 > 12) canvas.rect(ox, 2, 4 - (16 - r2), 1, [0x8f, 0xd8, 0xff, 0xcc]);
    [0, 4, 8, 12].forEach((x) => canvas.set(ox + ((x + shift) % 16), 3, [0xd8, 0xf6, 0xff, 0xdd]));
    [2, 10].forEach((x) => canvas.set(ox + ((x + shift) % 16), 0, [0xd8, 0xf6, 0xff, 0x88]));
  } else {
    // submerged fill: softer internal shimmer, no surface line
    [2, 7, 12].forEach((x) => canvas.set(ox + ((x + shift) % 16), 2, [0xc8, 0xf0, 0xff, 0x55]));
    [4, 9, 14].forEach((x) => canvas.set(ox + ((x + shift + 2) % 16), 6, [0xc8, 0xf0, 0xff, 0x44]));
  }
  // deeper shimmer
  canvas.set(ox + ((3 + shift) % 16), 8, [0xc8, 0xf0, 0xff, 0x88]);
  canvas.set(ox + ((10 + shift) % 16), 10, [0xc8, 0xf0, 0xff, 0x88]);
  canvas.set(ox + ((6 + shift) % 16), 13, [0xc8, 0xf0, 0xff, 0x77]);
  canvas.set(ox + ((14 + shift) % 16), 5, [0xc8, 0xf0, 0xff, 0x55]);
}

function drawLadder(canvas, ox) {
  // Transparent/passable block with wooden ladder rails and rungs.
  const rail = [0xa8, 0x6a, 0x3a, 0xff];
  const railLight = [0xd8, 0x9a, 0x62, 0xff];
  const railDark = [0x6f, 0x3f, 0x1f, 0xff];
  const rung = [0xc9, 0x88, 0x52, 0xff];
  const rungLight = [0xea, 0xb0, 0x7a, 0xff];
  // left rail
  canvas.rect(ox + 3, 0, 2, 16, rail);
  canvas.rect(ox + 3, 0, 1, 16, railLight);
  canvas.set(ox + 4, 0, railDark); canvas.set(ox + 4, 15, railDark);
  // right rail
  canvas.rect(ox + 11, 0, 2, 16, rail);
  canvas.rect(ox + 11, 0, 1, 16, railLight);
  canvas.set(ox + 12, 0, railDark); canvas.set(ox + 12, 15, railDark);
  // rungs
  for (const y of [2, 6, 10, 14]) {
    canvas.rect(ox + 5, y, 6, 1, rung);
    canvas.rect(ox + 5, y, 5, 1, rungLight);
    canvas.set(ox + 10, y, railDark);
  }
  // little bolts
  for (const y of [2, 6, 10, 14]) {
    canvas.set(ox + 4, y, [0x5a, 0x33, 0x18, 0xff]);
    canvas.set(ox + 11, y, [0x5a, 0x33, 0x18, 0xff]);
  }
}

export function buildTilesSheet() {
  const canvas = new Canvas(TILE_CELL * 21, TILE_CELL);
  drawGroundTop(canvas, TILE_FRAMES.GROUND_TOP * TILE_CELL);
  drawGroundFill(canvas, TILE_FRAMES.GROUND_FILL * TILE_CELL);
  drawBlock(canvas, TILE_FRAMES.BLOCK * TILE_CELL);
  drawPlatform(canvas, TILE_FRAMES.PLATFORM * TILE_CELL);
  drawCrate(canvas, TILE_FRAMES.CRATE * TILE_CELL, 0);
  drawCrate(canvas, TILE_FRAMES.CRATE_DAMAGED_1 * TILE_CELL, 1);
  drawCrate(canvas, TILE_FRAMES.CRATE_DAMAGED_2 * TILE_CELL, 2);
  drawFlagBottom(canvas, TILE_FRAMES.FLAG_BOTTOM * TILE_CELL);
  drawFlagTop(canvas, TILE_FRAMES.FLAG_TOP * TILE_CELL);
  drawBreakableStone(canvas, TILE_FRAMES.BREAKABLE_STONE * TILE_CELL, 0);
  drawBreakableStone(canvas, TILE_FRAMES.BREAKABLE_STONE_DAMAGED_1 * TILE_CELL, 1);
  drawBreakableStone(canvas, TILE_FRAMES.BREAKABLE_STONE_DAMAGED_2 * TILE_CELL, 2);
  drawWater(canvas, TILE_FRAMES.WATER_TOP_0 * TILE_CELL, true, 0);
  drawWater(canvas, TILE_FRAMES.WATER_TOP_1 * TILE_CELL, true, 4);
  drawWater(canvas, TILE_FRAMES.WATER_TOP_2 * TILE_CELL, true, 8);
  drawWater(canvas, TILE_FRAMES.WATER_TOP_3 * TILE_CELL, true, 12);
  drawWater(canvas, TILE_FRAMES.WATER_FILL_0 * TILE_CELL, false, 0);
  drawWater(canvas, TILE_FRAMES.WATER_FILL_1 * TILE_CELL, false, 4);
  drawWater(canvas, TILE_FRAMES.WATER_FILL_2 * TILE_CELL, false, 8);
  drawWater(canvas, TILE_FRAMES.WATER_FILL_3 * TILE_CELL, false, 12);
  drawLadder(canvas, TILE_FRAMES.LADDER * TILE_CELL);
  return canvas;
}

export function buildManifest() {
  const contract = loadCoreBlockContract();
  return {
    framework: 'pixel-forge',
    version: 1,
    kind: 'blocks',
    contractSource: contract.source,
    cell: { w: TILE_CELL, h: TILE_CELL },
    sheet: 'assets/blocks/tiles.png',
    frames: TILE_FRAMES,
    blocks: getBlockDefs(),
    generatedAt: 'deterministic',
  };
}

const PER_BLOCK_DEFS = [
  { id: 'ground', files: [['top.png', (c) => drawGroundTop(c, 0)], ['fill.png', (c) => drawGroundFill(c, 0)]] },
  { id: 'block', files: [['default.png', (c) => drawBlock(c, 0)]] },
  { id: 'platform', files: [['default.png', (c) => drawPlatform(c, 0)]] },
  {
    id: 'crate',
    files: [
      ['intact.png', (c) => drawCrate(c, 0, 0)],
      ['damaged_1.png', (c) => drawCrate(c, 0, 1)],
      ['damaged_2.png', (c) => drawCrate(c, 0, 2)],
    ],
  },
  { id: 'flag_bottom', files: [['default.png', (c) => drawFlagBottom(c, 0)]] },
  { id: 'flag_top', files: [['default.png', (c) => drawFlagTop(c, 0)]] },
  { id: 'breakable_stone', files: [['intact.png', (c) => drawBreakableStone(c, 0, 0)], ['damaged_1.png', (c) => drawBreakableStone(c, 0, 1)], ['damaged_2.png', (c) => drawBreakableStone(c, 0, 2)]] },
  { id: 'water', files: [['top.png', (c) => drawWater(c, 0, true, 0)], ['top_1.png', (c) => drawWater(c, 0, true, 4)], ['top_2.png', (c) => drawWater(c, 0, true, 8)], ['top_3.png', (c) => drawWater(c, 0, true, 12)], ['fill.png', (c) => drawWater(c, 0, false, 0)], ['fill_1.png', (c) => drawWater(c, 0, false, 4)], ['fill_2.png', (c) => drawWater(c, 0, false, 8)], ['fill_3.png', (c) => drawWater(c, 0, false, 12)]] },
  { id: 'ladder', files: [['default.png', (c) => drawLadder(c, 0)]] },
];

function perBlockOutputs() {
  const out = [];
  for (const def of PER_BLOCK_DEFS) {
    const dir = join(ROOT, 'assets/blocks', def.id);
    for (const [name] of def.files) out.push(join(dir, name));
    out.push(join(dir, 'manifest.json'));
  }
  return out;
}

export function writePerBlockSprites(stats = createStats()) {
  const out = [];
  for (const def of PER_BLOCK_DEFS) {
    const dir = join(ROOT, 'assets/blocks', def.id);
    mkdirSync(dir, { recursive: true });
    for (const [name, draw] of def.files) {
      const c = new Canvas(TILE_CELL, TILE_CELL);
      draw(c);
      const path = join(dir, name);
      writeBufferIfChanged(path, encodePng(c), stats);
      out.push(path);
    }
    writeJsonIfChanged(
      join(dir, 'manifest.json'),
      {
        id: def.id,
        sprites: def.files.map(([f]) => f),
        sheet: 'assets/blocks/tiles.png',
        contract: CORE_BLOCKS_PATH.replace(ROOT + '/', ''),
      },
      stats,
    );
  }
  return out;
}

export function writeOutputs(opts = {}) {
  const syncRuntimeTiles = opts.syncRuntime ?? opts.syncRuntimeTiles ?? true;
  const perBlock = opts.perBlock ?? true;
  const force = opts.force ?? false;
  const stats = opts.stats ?? createStats();
  const cache = opts.cache ?? loadCache();

  const outputs = [join(GENERATED_DIR, 'tiles.blocks.png'), MANIFEST_PATH];
  if (syncRuntimeTiles) outputs.push(RUNTIME_TILES_PATH);
  if (perBlock) outputs.push(...perBlockOutputs());

  const fp = fingerprint([
    { kind: 'file', path: CORE_BLOCKS_PATH },
    { kind: 'files', paths: [
      join(ROOT, 'tools/pixel-forge/src/blocks.mjs'),
      join(ROOT, 'tools/pixel-forge/src/palette.mjs'),
      join(ROOT, 'tools/pixel-forge/src/png.mjs'),
    ]},
    `sync:${syncRuntimeTiles}`,
    `perBlock:${perBlock}`,
  ]);

  if (scopeCached(cache, 'blocks', fp, outputs, force)) {
    stats.skippedScopes += 1;
    if (!opts.cache) saveCache(cache);
    return { sheet: { w: TILE_CELL * 12, h: TILE_CELL }, png: null, manifest: MANIFEST_PATH, perBlockFiles: perBlock ? perBlockOutputs().filter((p) => p.endsWith('.png')) : [], stats, skipped: true };
  }

  mkdirSync(GENERATED_DIR, { recursive: true });
  const sheet = buildTilesSheet();
  const png = encodePng(sheet);
  writeBufferIfChanged(join(GENERATED_DIR, 'tiles.blocks.png'), png, stats);
  writeJsonIfChanged(MANIFEST_PATH, buildManifest(), stats);
  if (syncRuntimeTiles) {
    mkdirSync(dirname(RUNTIME_TILES_PATH), { recursive: true });
    writeBufferIfChanged(RUNTIME_TILES_PATH, png, stats);
  }
  const perBlockFiles = perBlock ? writePerBlockSprites(stats) : [];

  updateScopeCache(cache, 'blocks', fp, outputs);
  if (!opts.cache) saveCache(cache);
  return { sheet, png, manifest: MANIFEST_PATH, perBlockFiles, stats, skipped: false };
}
