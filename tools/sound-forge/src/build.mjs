import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { tones } from './tones.mjs';
import { sfx } from './sfx.mjs';
import { music } from './music.mjs';
import { renderSfx, renderMusic } from './render.mjs';
import { writeWav } from './wav.mjs';
import { validateAll } from './validate.mjs';
import { fingerprint, getCacheMeta, isCached, loadCache, saveCache, updateCache, writeJsonIfChanged } from './cache.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const OUT = path.join(ROOT, 'assets/audio/generated');

function ensureDir(p) { fs.mkdirSync(p, { recursive: true }); }

function usedTonesFromSfx(def) {
  return [...new Set((def.events || []).map((ev) => ev.tone).filter(Boolean))]
    .map((id) => [id, tones[id] ?? null]);
}

function usedTonesFromMusic(def) {
  return [...new Set((def.tracks || []).map((t) => t.instrument || t.tone).filter(Boolean))]
    .map((id) => [id, tones[id] ?? null]);
}

export function buildAll(opts = {}) {
  const force = !!opts.force;
  const errors = validateAll({ tones, sfx, music });
  if (errors.length) {
    const err = new Error('sound-forge validation failed');
    err.errors = errors;
    throw err;
  }
  ensureDir(OUT);
  const cache = loadCache();
  const stats = { rendered: 0, skipped: 0 };
  const sampleRate = 22050;
  const manifest = { version: 1, sampleRate, tones: Object.keys(tones), sfx: {}, music: {} };

  for (const [id, def] of Object.entries(sfx)) {
    const rel = `assets/audio/generated/sfx/${id}.wav`;
    const outPath = path.join(ROOT, rel);
    const fp = fingerprint(['sfx', id, def, usedTonesFromSfx(def), sampleRate, 1]);
    const outputs = [outPath];
    if (isCached(cache, `sfx:${id}`, fp, outputs, force)) {
      const meta = getCacheMeta(cache, `sfx:${id}`);
      const size = fs.statSync(outPath).size;
      const duration = meta?.duration ?? Math.max(0, (size - 44) / 2 / sampleRate);
      manifest.sfx[id] = { id, file: rel, duration, loop: false };
      stats.skipped += 1;
      console.log(`sfx: ${id} (cache hit)`);
      continue;
    }
    const rendered = renderSfx(def, tones, { sampleRate });
    writeWav(outPath, rendered.samples, rendered.sampleRate, 1);
    const meta = { duration: rendered.samples.length / rendered.sampleRate, loop: false };
    updateCache(cache, `sfx:${id}`, fp, outputs, meta);
    manifest.sfx[id] = { id, file: rel, duration: meta.duration, loop: false };
    stats.rendered += 1;
    console.log(`sfx: ${id}`);
  }

  for (const [id, def] of Object.entries(music)) {
    const rel = `assets/audio/generated/music/${id}.wav`;
    const outPath = path.join(ROOT, rel);
    const fp = fingerprint(['music', id, def, usedTonesFromMusic(def), sampleRate, 1]);
    const outputs = [outPath];
    if (isCached(cache, `music:${id}`, fp, outputs, force)) {
      const meta = getCacheMeta(cache, `music:${id}`);
      const size = fs.statSync(outPath).size;
      const duration = meta?.duration ?? Math.max(0, (size - 44) / 2 / sampleRate);
      manifest.music[id] = {
        id,
        file: rel,
        duration,
        loop: meta?.loop ?? !!def.loop,
        bpm: meta?.bpm ?? Number(def.bpm ?? 120),
        lengthBeats: meta?.lengthBeats ?? Number(def.lengthBeats ?? 0),
      };
      stats.skipped += 1;
      console.log(`music: ${id} (cache hit)`);
      continue;
    }
    const rendered = renderMusic(def, tones, { sampleRate });
    writeWav(outPath, rendered.samples, rendered.sampleRate, 1);
    const meta = {
      duration: rendered.samples.length / rendered.sampleRate,
      loop: !!rendered.loop,
      bpm: rendered.bpm,
      lengthBeats: rendered.lengthBeats,
    };
    updateCache(cache, `music:${id}`, fp, outputs, meta);
    manifest.music[id] = { id, file: rel, ...meta };
    stats.rendered += 1;
    console.log(`music: ${id}`);
  }

  ensureDir(path.join(ROOT, 'assets/audio'));
  const manifestPath = path.join(ROOT, 'assets/audio/manifest.json');
  const manifestChanged = writeJsonIfChanged(manifestPath, manifest);
  saveCache(cache);
  console.log(`manifest: assets/audio/manifest.json${manifestChanged ? '' : ' (unchanged)'}`);
  console.log(`sound-forge: rendered ${stats.rendered}, skipped ${stats.skipped}`);
  return { manifest, stats };
}
