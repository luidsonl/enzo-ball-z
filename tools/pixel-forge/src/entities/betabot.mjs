// Betabot entity sprite generation/validation.
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Canvas, encodePng } from '../png.mjs';
import { P } from '../palette.mjs';
import {
  fingerprint,
  loadCache,
  saveCache,
  scopeCached,
  updateScopeCache,
  writeJsonIfChanged,
  writePngIfChanged,
} from '../cache.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../../../..');

const TYPES = [
  { id: 'betabot_jumper', accent: '#ffd84d', cue: 'jumper' },
  { id: 'betabot_puncher', accent: '#ff7878', cue: 'puncher' },
  { id: 'betabot_flyer', accent: '#78c8ff', cue: 'flyer' },
  { id: 'betabot_enzotella', accent: '#a06e46', cue: 'enzotella' },
  { id: 'betabot_mogger', accent: '#b48cff', cue: 'mogger' },
  { id: 'betabot_screamer', accent: '#78ffb4', cue: 'screamer' },
];

const FRAME_NAMES = ['idle_a', 'idle_b', 'walk_a', 'walk_b', 'hurt', 'dying_a', 'dying_b', 'attack_a'];

function px(c, x, y, color) {
  c.rect(Math.round(x), Math.round(y), 1, 1, color);
}

function drawBot(c, ox, frame, spec) {
  const hurt = frame === 'hurt';
  const dying = frame === 'dying_a' || frame === 'dying_b';
  const attack = frame === 'attack_a';
  const bob = frame === 'idle_b' || frame === 'walk_b' ? 1 : 0;
  const walk = frame === 'walk_a' ? -1 : frame === 'walk_b' ? 1 : 0;
  const body = hurt ? '#ffb0b8' : dying ? '#8a96a0' : '#9aa6b3';
  const dark = hurt ? '#c86a74' : dying ? '#5a646c' : '#5a6672';
  const light = '#d8e2ee';
  const eye = hurt ? '#ff6a7a' : '#7cffff';
  const accent = spec.accent;

  if (dying) {
    const squashed = frame === 'dying_b';
    const h = squashed ? 8 : 11;
    const w = squashed ? 22 : 20;
    const x = ox + (32 - w) / 2;
    const y = 30 - h;
    c.rect(x, y, w, h, body);
    c.rect(x, y, w, 1, dark);
    c.rect(x, y + h - 1, w, 1, dark);
    c.rect(x, y, 1, h, dark);
    c.rect(x + w - 1, y, 1, h, dark);
    c.rect(x + 4, y + 3, 2, 2, P.outline);
    c.rect(x + w - 6, y + 3, 2, 2, P.outline);
    c.rect(x + w / 2 - 2, y + h - 4, 4, 2, accent);
    return;
  }

  const x = ox + 6;
  const y = 8 + bob;
  const w = 20;
  const h = 18;
  // antenna
  c.rect(x + w / 2 - 1, y - 4, 2, 4, dark);
  c.rect(x + w / 2 - 2, y - 6, 4, 2, accent);
  // head
  c.rect(x + 2, y, w - 4, 8, body);
  c.rect(x + 2, y, w - 4, 1, dark);
  c.rect(x + 2, y + 7, w - 4, 1, dark);
  c.rect(x + 2, y, 1, 8, dark);
  c.rect(x + w - 3, y, 1, 8, dark);
  // eyes
  c.rect(x + 5, y + 3, 2, 2, eye);
  c.rect(x + w - 7, y + 3, 2, 2, eye);
  // mouth/vents
  if (!(attack && spec.cue === 'screamer')) {
    c.rect(x + 8, y + 6, 4, 1, dark);
  }
  // torso
  c.rect(x, y + 8, w, 10, body);
  c.rect(x, y + 8, w, 1, dark);
  c.rect(x, y + 17, w, 1, dark);
  c.rect(x, y + 8, 1, 10, dark);
  c.rect(x + w - 1, y + 8, 1, 10, dark);
  // chest light
  c.rect(x + w / 2 - 2, y + 11, 4, 3, accent);
  c.rect(x + w / 2 - 1, y + 12, 2, 1, light);
  // arms
  c.rect(x - 2, y + 10, 2, 5, dark);
  c.rect(x + w, y + 10, 2, 5, dark);
  // legs / hover
  if (spec.cue === 'flyer') {
    // cape
    c.rect(x - 3, y + 9, 3, 10, '#d85a5a');
    c.rect(x - 3, y + 9, 1, 10, '#8f2f36');
    // thruster
    c.rect(x + 4, y + 18 + (frame === 'idle_b' ? 1 : 0), 4, 3, '#6a7480');
    c.rect(x + w - 8, y + 18 + (frame === 'idle_b' ? 1 : 0), 4, 3, '#6a7480');
    c.rect(x + 5, y + 21 + (frame === 'idle_b' ? 1 : 0), 2, 2, '#78dcff');
    c.rect(x + w - 7, y + 21 + (frame === 'idle_b' ? 1 : 0), 2, 2, '#78dcff');
  } else {
    const legA = walk;
    const legB = -walk;
    c.rect(x + 4 + legA, y + 18, 4, 5, dark);
    c.rect(x + w - 8 + legB, y + 18, 4, 5, dark);
    c.rect(x + 3 + legA, y + 22, 6, 2, '#4a545e');
    c.rect(x + w - 9 + legB, y + 22, 6, 2, '#4a545e');
  }

  // cues per type
  if (spec.cue === 'jumper') {
    // sneakers
    c.rect(x + 2, y + 22, 7, 2, '#f0f2f6');
    c.rect(x + w - 9, y + 22, 7, 2, '#f0f2f6');
    c.rect(x + 3, y + 23, 5, 1, accent);
    c.rect(x + w - 8, y + 23, 5, 1, accent);
    c.rect(x + 4, y + 21, 1, 1, accent);
    c.rect(x + w - 5, y + 21, 1, 1, accent);
  } else if (spec.cue === 'puncher') {
    // smartwatch
    c.rect(x + w + 0, y + 11, 3, 3, '#28323c');
    c.rect(x + w + 0, y + 11, 3, 1, '#7cf6ff');
    // fist (extends when attacking)
    const punch = attack ? 4 : 0;
    c.rect(x + w + 2 + punch, y + 13 - (attack ? 1 : 0), 4, 4, light);
    c.rect(x + w + 2 + punch, y + 16 - (attack ? 1 : 0), 4, 1, dark);
    if (attack) {
      c.rect(x + w + 7 + punch, y + 14, 2, 1, '#ffffffaa');
      c.rect(x + w + 7 + punch, y + 16, 1, 1, '#ffffff88');
    }
  } else if (spec.cue === 'enzotella') {
    // wooden-ish gun
    c.rect(x + w + 1, y + 12, 9, 3, '#8a5a3a');
    c.rect(x + w + 2, y + 10, 4, 2, '#a06e46');
    c.rect(x + w + 8, y + 13, 2, 2, '#5a3a28');
  } else if (spec.cue === 'mogger') {
    // futuristic gun
    c.rect(x + w + 1, y + 12, 9, 3, '#8a96a8');
    c.rect(x + w + 2, y + 10, 3, 2, '#6f7f96');
    c.rect(x + w + 8, y + 13, 2, 1, '#7cffff');
    c.rect(x + w + 4, y + 13, 2, 1, accent);
  } else if (spec.cue === 'screamer') {
    // headphones
    c.rect(x + 1, y + 1, 2, 6, '#3a4450');
    c.rect(x + w - 3, y + 1, 2, 6, '#3a4450');
    c.rect(x + 3, y - 1, w - 6, 2, '#3a4450');
    c.rect(x + 0, y + 3, 3, 4, accent);
    c.rect(x + w - 3, y + 3, 3, 4, accent);
    // sound marks / scream
    if (attack) {
      c.rect(x + w + 2, y + 2, 1, 1, accent);
      c.rect(x + w + 4, y + 4, 1, 1, accent);
      c.rect(x + w + 6, y + 6, 1, 1, accent);
      c.rect(x + w + 3, y + 8, 1, 1, accent);
      c.rect(x + w + 5, y + 10, 1, 1, accent);
      c.rect(x + 8, y + 5, 4, 3, '#2a1020');
      c.rect(x + 9, y + 6, 2, 1, '#ff7aa0');
    } else {
      c.rect(x + w + 3, y + 3, 1, 1, accent);
      c.rect(x + w + 4, y + 5, 1, 1, accent);
    }
  }
}

function drawFrame(c, ox, name, spec) {
  drawBot(c, ox, name, spec);
}

export function buildBetabotAssets(opts = {}) {
  const force = opts.force ?? false;
  const stats = opts.stats ?? { written: 0, skipped: 0, skippedScopes: 0 };
  const cache = opts.cache ?? loadCache();
  const files = [];

  for (const spec of TYPES) {
    const dir = join(ROOT, 'assets/entities', spec.id);
    const outputs = [
      join(dir, 'sheet.png'),
      join(dir, 'atlas.json'),
      join(dir, 'manifest.json'),
    ];
    const fp = fingerprint([
      { kind: 'files', paths: [
        join(ROOT, 'tools/pixel-forge/src/entities/betabot.mjs'),
        join(ROOT, 'tools/pixel-forge/src/entities.mjs'),
        join(ROOT, 'tools/pixel-forge/src/palette.mjs'),
        join(ROOT, 'tools/pixel-forge/src/png.mjs'),
      ]},
      { kind: 'text', text: spec.id + '|' + spec.accent + '|' + spec.cue },
    ]);
    if (scopeCached(cache, `entity:${spec.id}`, fp, outputs, force)) {
      stats.skippedScopes += 1;
      files.push(`assets/entities/${spec.id}/sheet.png`, `assets/entities/${spec.id}/atlas.json`);
      continue;
    }

    const sheet = new Canvas(32 * FRAME_NAMES.length, 32);
    FRAME_NAMES.forEach((name, i) => drawFrame(sheet, i * 32, name, spec));
    mkdirSync(dir, { recursive: true });
    writePngIfChanged(join(dir, 'sheet.png'), sheet, stats, encodePng);
    const atlas = {
      image: 'sheet.png',
      cell: { w: 32, h: 32 },
      frames: Object.fromEntries(FRAME_NAMES.map((name, i) => [name, { x: i * 32, y: 0, w: 32, h: 32 }])),
      clips: {
        idle: ['idle_a', 'idle_b'],
        walk: ['walk_a', 'walk_b'],
        hurt: ['hurt'],
        dying: ['dying_a', 'dying_b'],
      },
    };
    writeJsonIfChanged(join(dir, 'atlas.json'), atlas, stats);
    writeJsonIfChanged(join(dir, 'manifest.json'), {
      framework: 'pixel-forge',
      id: spec.id,
      sheet: 'sheet.png',
      atlas: 'atlas.json',
      clips: Object.keys(atlas.clips),
    }, stats);
    updateScopeCache(cache, `entity:${spec.id}`, fp, outputs);
    files.push(`assets/entities/${spec.id}/sheet.png`, `assets/entities/${spec.id}/atlas.json`);
  }

  if (!opts.cache) saveCache(cache);
  return files;
}

export function validateBetabotAssets(errors = []) {
  for (const spec of TYPES) {
    for (const name of ['sheet.png', 'atlas.json', 'manifest.json']) {
      const p = join(ROOT, 'assets/entities', spec.id, name);
      if (!existsSync(p)) errors.push(`entity ${spec.id}: missing ${name}`);
    }
    const sheet = join(ROOT, 'assets/entities', spec.id, 'sheet.png');
    if (existsSync(sheet)) {
      try {
        const b = readFileSync(sheet);
        if (b.length < 24 || b[0] !== 137 || b[1] !== 80) errors.push(`entity ${spec.id}: invalid PNG sheet.png`);
      } catch {
        errors.push(`entity ${spec.id}: invalid PNG sheet.png`);
      }
    }
  }
  return errors;
}
