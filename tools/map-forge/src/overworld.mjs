import fs from 'node:fs';
import { parseOverworldText, serializeOverworldText, setOverworldTile, parseOverworldGrid, ensureOverworldStageDef } from './overworld_format.mjs';
export { parseOverworldText, serializeOverworldText, setOverworldTile, parseOverworldGrid, ensureOverworldStageDef };

export function readText(filePath) {
  return fs.readFileSync(filePath, 'utf8');
}

export function writeText(filePath, content) {
  fs.writeFileSync(filePath, content);
}

export function listOverworldStages(source) {
  const ow = parseOverworldText(source);
  return ow.legend
    .filter((e) => e.def?.top === 'stage' || e.def?.level)
    .map((e) => ({ symbol: e.symbol, ...(e.def || {}) }));
}

export function ensureOverworldStage(source, { symbol, id, level, name, base = 'grass', path = 'path' }) {
  const ow = parseOverworldText(source);
  const next = ensureOverworldStageDef(ow, { symbol, id, level, name, base, path });
  if (next === ow) return source;
  return serializeOverworldText(next);
}
