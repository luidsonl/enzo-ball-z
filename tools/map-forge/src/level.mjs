import fs from 'node:fs';
import path from 'node:path';
import { parseLevelText, serializeLevel, normalizeLegend, createEmptyLevel, ensureLegendEntry } from './level_format.mjs';

export { parseLevelText, serializeLevel, normalizeLegend, createEmptyLevel, ensureLegendEntry };

export function readLevelFile(filePath) {
  return parseLevelText(fs.readFileSync(filePath, 'utf8'));
}

export function writeLevelFile(filePath, level) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, serializeLevel(level));
}
