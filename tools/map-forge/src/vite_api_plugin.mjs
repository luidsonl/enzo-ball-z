import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { BLOCKS, ENEMIES, ITEMS, MARKERS, ALL_ENTRIES } from './palette.mjs';
import { parseLevelText, serializeLevel, normalizeLegend, createEmptyLevel } from './level_format.mjs';
import { readLevelFile, writeLevelFile } from './level.mjs';
import { syncLevelsRegistry, scanLevelFiles } from './levels_registry.mjs';
import { readText, writeText, listOverworldStages, ensureOverworldStage, parseOverworldText, serializeOverworldText } from './overworld.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const LEVELS_DIR = path.join(ROOT, 'assets/levels');
const OVERWORLD_FILE = path.join(ROOT, 'assets/overworld/world1.txt');

function json(res, status, data) {
  res.statusCode = status;
  res.setHeader('Content-Type', 'application/json; charset=utf-8');
  res.end(JSON.stringify(data));
}

async function readBody(req) {
  const chunks = [];
  for await (const chunk of req) chunks.push(chunk);
  const raw = Buffer.concat(chunks).toString('utf8');
  if (!raw) return null;
  return JSON.parse(raw);
}

function levelPath(id) {
  if (!id || /[\\/\0]/.test(id)) throw new Error('Invalid level id');
  return path.join(LEVELS_DIR, `${id}.txt`);
}

export function mapForgeApiPlugin() {
  return {
    name: 'map-forge-api',
    configureServer(server) {
      server.middlewares.use(async (req, res, next) => {
        try {
          const url = new URL(req.url || '/', 'http://localhost');
          if (!url.pathname.startsWith('/api/')) return next();

          if (req.method === 'GET' && url.pathname === '/api/palette') {
            return json(res, 200, { blocks: BLOCKS, markers: MARKERS, enemies: ENEMIES, items: ITEMS, entries: ALL_ENTRIES });
          }

          if (req.method === 'GET' && url.pathname === '/api/levels') {
            const ids = scanLevelFiles(LEVELS_DIR);
            return json(res, 200, { levels: ids });
          }

          if (req.method === 'POST' && url.pathname === '/api/levels/sync') {
            const result = syncLevelsRegistry(ROOT);
            return json(res, 200, { ok: true, ...result, outPath: path.relative(ROOT, result.outPath) });
          }

          if (req.method === 'GET' && url.pathname === '/api/level') {
            const id = url.searchParams.get('id');
            const file = levelPath(id);
            if (!fs.existsSync(file)) return json(res, 404, { error: 'Level not found' });
            const level = readLevelFile(file);
            return json(res, 200, { id, path: path.relative(ROOT, file), ...level, source: serializeLevel(level) });
          }

          if (req.method === 'POST' && url.pathname === '/api/level') {
            const body = await readBody(req);
            const id = String(body?.id || '').trim();
            if (!id) return json(res, 400, { error: 'Missing id' });
            const file = levelPath(id);
            if (fs.existsSync(file) && !body?.force) return json(res, 409, { error: 'Level already exists' });
            const level = createEmptyLevel({
              id,
              name: body?.name || id,
              world: body?.world || 'green_hills',
              background: body?.background || 'hills_day',
              music: body?.music || 'stage_theme',
              stage: Number(body?.stage || 1),
              width: Number(body?.width || 60),
              height: Number(body?.height || 18),
              groundRows: Number(body?.groundRows ?? 2),
            });
            writeLevelFile(file, level);
            const sync = syncLevelsRegistry(ROOT);
            return json(res, 200, { ok: true, id, path: path.relative(ROOT, file), level, synced: sync.ids.length });
          }

          if (req.method === 'PUT' && url.pathname === '/api/level') {
            const body = await readBody(req);
            const id = String(body?.id || '').trim();
            if (!id) return json(res, 400, { error: 'Missing id' });
            const file = levelPath(id);
            let level;
            if (typeof body?.source === 'string') {
              level = parseLevelText(body.source);
            } else if (body?.level) {
              level = body.level;
            } else {
              return json(res, 400, { error: 'Missing source or level' });
            }
            // ensure meta updates from body if provided
            if (body?.meta && typeof body.meta === 'object') {
              level.meta = { ...level.meta, ...body.meta };
            }
            level = normalizeLegend(level);
            writeLevelFile(file, level);
            syncLevelsRegistry(ROOT);
            return json(res, 200, { ok: true, id, path: path.relative(ROOT, file), level, source: serializeLevel(level) });
          }

          if (req.method === 'GET' && url.pathname === '/api/overworld') {
            const source = readText(OVERWORLD_FILE);
            const parsed = parseOverworldText(source);
            const stages = listOverworldStages(source);
            return json(res, 200, {
              path: path.relative(ROOT, OVERWORLD_FILE),
              source,
              stages,
              grid: parsed.grid,
              meta: parsed.meta,
              legend: parsed.legend,
              pathGroups: parsed.pathGroups,
              width: parsed.width,
              height: parsed.height,
            });
          }

          if (req.method === 'PUT' && url.pathname === '/api/overworld') {
            const body = await readBody(req);
            let nextSource = null;
            if (body?.overworld && typeof body.overworld === 'object') {
              nextSource = serializeOverworldText(body.overworld);
            } else if (typeof body?.source === 'string') {
              nextSource = body.source;
            }
            if (typeof nextSource !== 'string') return json(res, 400, { error: 'Missing source or overworld' });
            writeText(OVERWORLD_FILE, nextSource);
            const parsed = parseOverworldText(nextSource);
            return json(res, 200, {
              ok: true,
              source: nextSource,
              grid: parsed.grid,
              meta: parsed.meta,
              legend: parsed.legend,
              pathGroups: parsed.pathGroups,
              stages: listOverworldStages(nextSource),
            });
          }

          if (req.method === 'POST' && url.pathname === '/api/overworld/stage') {
            const body = await readBody(req);
            const symbol = String(body?.symbol || '').trim();
            const id = String(body?.id || '').trim();
            const level = String(body?.level || (id ? `assets/levels/${id}.txt` : '')).trim();
            const name = String(body?.name || id).trim();
            if (!symbol || !id || !level) return json(res, 400, { error: 'Missing symbol/id/level' });
            const src = readText(OVERWORLD_FILE);
            const next = ensureOverworldStage(src, { symbol, id, level, name, base: body?.base || 'grass', path: body?.path || 'path' });
            writeText(OVERWORLD_FILE, next);
            return json(res, 200, { ok: true, changed: next !== src });
          }

          return json(res, 404, { error: 'Not found' });
        } catch (err) {
          return json(res, 500, { error: String(err?.message || err) });
        }
      });
    },
  };
}
