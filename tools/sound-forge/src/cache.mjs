import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../../..');
export const CACHE_PATH = join(ROOT, 'tools/sound-forge/.build-cache.json');
export const TOOL_VERSION = '1';

export function sha256(bufferOrString) {
  return createHash('sha256').update(bufferOrString).digest('hex');
}

export function fingerprint(parts) {
  const h = createHash('sha256');
  h.update(`sound-forge-v${TOOL_VERSION}\0`);
  for (const part of Array.isArray(parts) ? parts : [parts]) {
    h.update(typeof part === 'string' ? part : JSON.stringify(part));
    h.update('\0');
  }
  return h.digest('hex');
}

export function loadCache() {
  if (!existsSync(CACHE_PATH)) return { version: 1, items: {} };
  try {
    const data = JSON.parse(readFileSync(CACHE_PATH, 'utf8'));
    if (!data || typeof data !== 'object' || !data.items) return { version: 1, items: {} };
    return data;
  } catch {
    return { version: 1, items: {} };
  }
}

export function saveCache(cache) {
  mkdirSync(dirname(CACHE_PATH), { recursive: true });
  writeFileSync(CACHE_PATH, JSON.stringify(cache, null, 2) + '\n');
}

export function isCached(cache, key, fp, outputs, force = false) {
  if (force) return false;
  const entry = cache.items?.[key];
  if (!entry || entry.fingerprint !== fp) return false;
  return outputs.every((p) => existsSync(p));
}

export function getCacheMeta(cache, key) {
  return cache.items?.[key]?.meta ?? null;
}

export function updateCache(cache, key, fp, outputs, meta = null) {
  cache.version = 1;
  cache.items ||= {};
  cache.items[key] = { fingerprint: fp, outputs, meta };
}

export function ensureDir(path) {
  mkdirSync(dirname(path), { recursive: true });
}

export function writeJsonIfChanged(path, value) {
  const next = JSON.stringify(value, null, 2) + '\n';
  if (existsSync(path)) {
    try {
      if (readFileSync(path, 'utf8') === next) return false;
    } catch {
      // rewrite
    }
  }
  ensureDir(path);
  writeFileSync(path, next);
  return true;
}
