import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { mkdirSync, existsSync } from 'node:fs';
import { Canvas, encodePng } from './png.mjs';
import { P } from './palette.mjs';
import { writeBufferIfChanged, createStats, fingerprint, loadCache, saveCache, scopeCached, updateScopeCache } from './cache.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../../..');
export const OUT_DIR = join(ROOT, 'assets/overworld/tiles');

export const OVERWORLD_TILES = [
  'grass','dirt','water','stone','mountain','tree','house','path','street','stage','stage_locked','stage_cleared'
];

function drawTile(name){
  const c = new Canvas(16,16);
  const C = {
    grass: P.grass || '#5fbf4a', grassL: P.grassLight || '#8fd46a', grassD: P.grassDark || '#3f8f3a',
    dirt: P.dirt || '#8a5a3a', dirtL: P.dirtLight || '#b07a55', dirtD: P.dirtDark || '#5a3520',
    water: '#4c8fe0', waterL: '#7ec8ff', waterD: '#2f5ea8',
    stone: P.stone || '#7d7f94', stoneL: P.stoneLight || '#a9abbd', stoneD: P.stoneDark || '#56576b',
    wood: P.wood || '#a9744a', woodL: P.woodLight || '#c99563', woodD: P.woodDark || '#744a2a',
    sand: P.sand || '#e7d08a', gold: P.gold || '#f6c445', white: P.white || '#f8f4e8',
    red: '#d84a4a', green: '#66cc66', black: '#1a1a1a',
  };
  if (name==='grass'){ c.rect(0,0,16,16,C.grass); c.rect(0,0,16,4,C.grassL); c.set(3,7,C.grassD); c.set(10,10,C.grassL); c.set(6,12,C.grassD); }
  else if (name==='dirt'){ c.rect(0,0,16,16,C.dirt); c.rect(2,3,2,1,C.dirtL); c.rect(9,8,2,1,C.dirtD); c.rect(5,12,3,1,C.dirtL); }
  else if (name==='water'){ c.rect(0,0,16,16,C.water); c.rect(0,4,16,1,C.waterL); c.rect(0,10,16,1,C.waterL); c.rect(2,2,3,1,C.waterD); }
  else if (name==='stone'){ c.rect(0,0,16,16,C.grass); c.rect(3,6,10,8,C.stone); c.rect(4,5,8,2,C.stoneL); c.rect(4,13,8,1,C.stoneD); }
  else if (name==='mountain'){ c.rect(0,0,16,16,C.grass); c.rect(2,8,12,8,C.stoneD); c.rect(5,4,6,4,C.stone); c.rect(7,2,2,2,C.stoneL); c.rect(7,2,1,1,C.white); }
  else if (name==='tree'){ c.rect(0,0,16,16,C.grass); c.rect(7,9,2,7,C.wood); c.rect(4,4,8,6,C.grassD); c.rect(5,2,6,3,C.grass); c.rect(6,3,2,2,C.grassL); }
  else if (name==='house'){ c.rect(0,0,16,16,C.grass); c.rect(3,8,10,8,C.woodL); c.rect(2,6,12,3,C.red); c.rect(7,11,2,5,C.woodD); c.rect(4,9,2,2,C.waterL); }
  else if (name==='path'){ c.rect(0,0,16,16,C.sand); c.rect(1,1,14,14,'#e9d79a'); c.rect(3,4,2,1,C.gold); c.rect(9,10,2,1,C.gold); }
  else if (name==='street'){ c.rect(0,0,16,16,C.stoneD); c.rect(1,1,14,14,C.stone); c.rect(2,7,3,1,C.gold); c.rect(9,7,3,1,C.gold); }
  else if (name==='stage'){ c.rect(0,0,16,16,C.sand); c.rect(2,2,12,12,C.gold); c.rect(4,4,8,8,'#ffe07a'); c.rect(7,7,2,2,C.white); }
  else if (name==='stage_locked'){ c.rect(0,0,16,16,C.sand); c.rect(2,2,12,12,'#d84a4a'); c.rect(4,4,8,8,'#f07a7a'); c.rect(7,7,2,2,C.white); }
  else if (name==='stage_cleared'){ c.rect(0,0,16,16,C.sand); c.rect(2,2,12,12,'#4fbf5a'); c.rect(4,4,8,8,'#9be89b'); c.rect(7,7,2,2,C.white); }
  return c;
}

export function buildOverworld(opts = {}){
  const stats = createStats();
  const cache = opts.noCache ? { version: 2, scopes: {} } : loadCache();
  const ctx = { stats, cache, noCache: !!opts.noCache, force: !!opts.force };
  const scope = 'overworld';
  const payload = { names: OVERWORLD_TILES };
  if (!ctx.noCache && !ctx.force && scopeCached(cache, scope, fingerprint(payload))) {
    stats.skippedScopes++; console.log('overworld: skip (cache hit)'); return stats;
  }
  mkdirSync(OUT_DIR, { recursive: true });
  for (const name of OVERWORLD_TILES){
    const out = join(OUT_DIR, `${name}.png`);
    writeBufferIfChanged(out, encodePng(drawTile(name)), ctx, { trackDir: false });
  }
  updateScopeCache(cache, scope, fingerprint(payload));
  saveCache(cache);
  console.log(`overworld tiles: ${OVERWORLD_TILES.length}`);
  return stats;
}
