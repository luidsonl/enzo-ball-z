#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { BLOCKS, ENEMIES, ITEMS, MARKERS, ALL_ENTRIES } from './src/palette.mjs';
import { createEmptyLevel, normalizeLegend, readLevelFile, writeLevelFile, serializeLevel } from './src/level.mjs';
import { syncLevelsRegistry } from './src/levels_registry.mjs';
import { readText, writeText, setOverworldTile, listOverworldStages, ensureOverworldStage } from './src/overworld.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const LEVELS_DIR = path.join(ROOT, 'assets/levels');
const OVERWORLD_FILE = path.join(ROOT, 'assets/overworld/world1.txt');

function usage() {
  console.log(`map-forge (Node) - create/edit EnzoBallZ level and overworld maps

Usage:
  node tools/map-forge/cli.mjs palette
  node tools/map-forge/cli.mjs levels list
  node tools/map-forge/cli.mjs levels sync
  node tools/map-forge/cli.mjs level inspect <level-id-or-path>
  node tools/map-forge/cli.mjs level create <id> [--name N] [--world W] [--background B] [--music M] [--stage N] [--width N] [--height N] [--ground 2]
  node tools/map-forge/cli.mjs level normalize <level-id-or-path>
  node tools/map-forge/cli.mjs level set <level-id-or-path> --row N --col N --ch C
  node tools/map-forge/cli.mjs overworld inspect
  node tools/map-forge/cli.mjs overworld set --row N --col N --ch C
  node tools/map-forge/cli.mjs overworld add-stage --symbol S --id 1x9 --level assets/levels/1x9.txt --name 9 [--base grass] [--path path]

Notes:
- Edits source files directly (assets/levels, assets/overworld, crates/enzo-core/src/levels.rs).
- Auto-generates legends/symbols from the palette when normalizing/creating levels.
- After creating a level, run "levels sync" (or use level create which syncs automatically).
`);
}

function parseArgs(argv) {
  const pos = [];
  const flags = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a.startsWith('--')) {
      const key = a.slice(2);
      const next = argv[i + 1];
      if (next == null || next.startsWith('--')) flags[key] = true;
      else { flags[key] = next; i++; }
    } else pos.push(a);
  }
  return { pos, flags };
}

function resolveLevelPath(idOrPath) {
  if (!idOrPath) throw new Error('Missing level id/path');
  if (idOrPath.endsWith('.txt') || idOrPath.includes('/')) return path.resolve(ROOT, idOrPath);
  return path.join(LEVELS_DIR, `${idOrPath}.txt`);
}

function cmdPalette() {
  console.log('Blocks:');
  for (const b of BLOCKS) console.log(`  ${b.defaultSymbol}  block:${b.id}  (${b.label})`);
  console.log('Markers:');
  for (const m of MARKERS) console.log(`  ${m.defaultSymbol}  marker:${m.id}  (${m.label})`);
  console.log('Enemies:');
  for (const e of ENEMIES) console.log(`  ${e.defaultSymbol}  enemy:${e.id}  (${e.label})`);
  console.log('Items:');
  for (const i of ITEMS) console.log(`  ${i.defaultSymbol}  item:${i.id}  (${i.label})`);
}

function cmdLevelsList() {
  const files = fs.existsSync(LEVELS_DIR) ? fs.readdirSync(LEVELS_DIR).filter(f=>f.endsWith('.txt')).sort() : [];
  for (const f of files) console.log(path.basename(f, '.txt'));
}

function cmdLevelsSync() {
  const { ids, outPath } = syncLevelsRegistry(ROOT);
  console.log(`synced ${ids.length} levels -> ${path.relative(ROOT, outPath)}`);
}

function cmdLevelInspect(idOrPath) {
  const file = resolveLevelPath(idOrPath);
  const level = readLevelFile(file);
  console.log(`file: ${path.relative(ROOT, file)}`);
  console.log(`name: ${level.meta.name}`);
  console.log(`world: ${level.meta.world}`);
  console.log(`background: ${level.meta.background}`);
  console.log(`music: ${level.meta.music}`);
  console.log(`stage: ${level.meta.stage}`);
  console.log(`size: ${level.width}x${level.height}`);
  console.log('legend:');
  for (const e of level.legend) console.log(`  ${e.symbol} = ${e.value}`);
}

function cmdLevelCreate(id, flags) {
  if (!id) throw new Error('Missing level id (e.g. 1x9)');
  const file = path.join(LEVELS_DIR, `${id}.txt`);
  if (fs.existsSync(file) && !flags.force) throw new Error(`Level already exists: ${path.relative(ROOT, file)} (use --force to overwrite)`);
  const level = createEmptyLevel({
    id,
    name: flags.name || id,
    world: flags.world || 'green_hills',
    background: flags.background || 'hills_day',
    music: flags.music || 'stage_theme',
    stage: Number(flags.stage || id.split('x')[1] || 1),
    width: Number(flags.width || 60),
    height: Number(flags.height || 18),
    groundRows: Number(flags.ground || 2),
  });
  writeLevelFile(file, level);
  console.log(`created ${path.relative(ROOT, file)}`);
  const { outPath } = syncLevelsRegistry(ROOT);
  console.log(`synced ${path.relative(ROOT, outPath)}`);
}

function cmdLevelNormalize(idOrPath) {
  const file = resolveLevelPath(idOrPath);
  const level = normalizeLegend(readLevelFile(file));
  writeLevelFile(file, level);
  console.log(`normalized ${path.relative(ROOT, file)}`);
}

function cmdLevelSet(idOrPath, flags) {
  const file = resolveLevelPath(idOrPath);
  const row = Number(flags.row);
  const col = Number(flags.col);
  const ch = String(flags.ch ?? '');
  if (!Number.isInteger(row) || !Number.isInteger(col) || ch.length !== 1) {
    throw new Error('level set requires --row N --col N --ch C (single char)');
  }
  const level = readLevelFile(file);
  if (row < 0 || row >= level.grid.length) throw new Error(`Row out of range: ${row}`);
  if (col < 0 || col >= level.width) throw new Error(`Col out of range: ${col}`);
  const line = [...level.grid[row]];
  line[col] = ch;
  level.grid[row] = line.join('');
  const normalized = normalizeLegend(level);
  writeLevelFile(file, normalized);
  console.log(`set ${path.relative(ROOT, file)} (${row},${col}) = '${ch}'`);
}

function cmdOverworldInspect() {
  const src = readText(OVERWORLD_FILE);
  const stages = listOverworldStages(src);
  console.log(`file: ${path.relative(ROOT, OVERWORLD_FILE)}`);
  console.log(`stages: ${stages.length}`);
  for (const s of stages) console.log(`  ${s.symbol} id=${s.id || ''} level=${s.level} name=${s.name || ''}`);
}

function cmdOverworldSet(flags) {
  const row = Number(flags.row);
  const col = Number(flags.col);
  const ch = String(flags.ch ?? '');
  if (!Number.isInteger(row) || !Number.isInteger(col) || ch.length !== 1) {
    throw new Error('overworld set requires --row N --col N --ch C');
  }
  const src = readText(OVERWORLD_FILE);
  writeText(OVERWORLD_FILE, setOverworldTile(src, row, col, ch));
  console.log(`set overworld (${row},${col}) = '${ch}'`);
}

function cmdOverworldAddStage(flags) {
  const symbol = String(flags.symbol || '');
  const id = String(flags.id || '');
  const level = String(flags.level || (id ? `assets/levels/${id}.txt` : ''));
  const name = String(flags.name || id);
  if (!symbol || !id || !level) throw new Error('overworld add-stage requires --symbol S --id 1x9 --level assets/levels/1x9.txt [--name N]');
  const src = readText(OVERWORLD_FILE);
  const next = ensureOverworldStage(src, { symbol, id, level, name, base: flags.base || 'grass', path: flags.path || 'path' });
  if (next === src) {
    console.log(`stage already present: ${id}`);
    return;
  }
  writeText(OVERWORLD_FILE, next);
  console.log(`added stage ${id} to overworld`);
}

function main() {
  const { pos, flags } = parseArgs(process.argv.slice(2));
  const [a, b, c] = pos;
  if (!a || a === 'help' || a === '--help') return usage();
  if (a === 'palette') return cmdPalette();
  if (a === 'levels' && b === 'list') return cmdLevelsList();
  if (a === 'levels' && b === 'sync') return cmdLevelsSync();
  if (a === 'level' && b === 'inspect') return cmdLevelInspect(c);
  if (a === 'level' && b === 'create') return cmdLevelCreate(c, flags);
  if (a === 'level' && b === 'normalize') return cmdLevelNormalize(c);
  if (a === 'level' && b === 'set') return cmdLevelSet(c, flags);
  if (a === 'overworld' && b === 'inspect') return cmdOverworldInspect();
  if (a === 'overworld' && b === 'set') return cmdOverworldSet(flags);
  if (a === 'overworld' && b === 'add-stage') return cmdOverworldAddStage(flags);
  usage();
  process.exitCode = 1;
}

main();
