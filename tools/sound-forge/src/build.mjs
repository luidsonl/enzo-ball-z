import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { tones } from './tones.mjs';
import { sfx } from './sfx.mjs';
import { music } from './music.mjs';
import { renderSfx, renderMusic } from './render.mjs';
import { writeWav } from './wav.mjs';
import { validateAll } from './validate.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const OUT = path.join(ROOT, 'assets/audio/generated');

function ensureDir(p) { fs.mkdirSync(p, { recursive: true }); }

export function buildAll() {
  const errors = validateAll({ tones, sfx, music });
  if (errors.length) {
    const err = new Error('sound-forge validation failed');
    err.errors = errors;
    throw err;
  }
  ensureDir(OUT);
  const manifest = { version: 1, sampleRate: 44100, tones: Object.keys(tones), sfx: {}, music: {} };

  for (const [id, def] of Object.entries(sfx)) {
    const rendered = renderSfx(def, tones);
    const rel = `assets/audio/generated/sfx/${id}.wav`;
    writeWav(path.join(ROOT, rel), rendered.samples, rendered.sampleRate, 1);
    manifest.sfx[id] = { id, file: rel, duration: rendered.samples.length / rendered.sampleRate, loop: false };
    console.log(`sfx: ${id}`);
  }

  for (const [id, def] of Object.entries(music)) {
    const rendered = renderMusic(def, tones);
    const rel = `assets/audio/generated/music/${id}.wav`;
    writeWav(path.join(ROOT, rel), rendered.samples, rendered.sampleRate, 1);
    manifest.music[id] = { id, file: rel, duration: rendered.samples.length / rendered.sampleRate, loop: !!rendered.loop, bpm: rendered.bpm, lengthBeats: rendered.lengthBeats };
    console.log(`music: ${id}`);
  }

  ensureDir(path.join(ROOT, 'assets/audio'));
  fs.writeFileSync(path.join(ROOT, 'assets/audio/manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
  console.log(`manifest: assets/audio/manifest.json`);
  return manifest;
}
