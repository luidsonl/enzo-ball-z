import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Canvas, encodePng } from './png.mjs';
import { P } from './palette.mjs';
import { HUMANOID_FRAMES } from './entities.mjs';
import { poseFromFrame, WALK_GAIT, RUN_GAIT } from './entities/humanoid.mjs';
import {
  createStats,
  fingerprint,
  loadCache,
  saveCache,
  scopeCached,
  updateScopeCache,
  writeJsonIfChanged,
  writePngIfChanged,
} from './cache.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../../..');
export const CORE_ITEMS_PATH = join(ROOT, 'assets/definitions/generated/items.json');

const VISUAL_HINTS = {
  sword: { bg: '#3a4a6b', fg: '#d8e8ff', world: 'blade', equipped: 'blade', layer: 'hands' },
  bow: { bg: '#5a3a22', fg: P.woodLight, world: 'bow', equipped: 'bow', layer: 'hands' },
  body: { bg: '#555b66', fg: '#cfd8e6', world: 'plate', equipped: 'plate', layer: 'body' },
  amulet: { bg: '#2f5a4a', fg: '#8fffd8', world: 'gem', equipped: 'gem', layer: 'accessory' },
  enzotella_gun: { bg: '#2d3a2a', fg: '#7a5a3a', accent: '#b8a27a', world: 'enzotella_gun', equipped: 'enzotella_gun', layer: 'hands' },
  mogger_gun: { bg: '#1f2a3a', fg: '#d8e4f0', accent: '#7cf6ff', world: 'mogger_gun', equipped: 'mogger_gun', layer: 'hands' },
  sword_67: { bg: '#2a355f', fg: '#7cf6ff', accent: '#ffd84d', world: 'blade67', equipped: 'blade67', layer: 'hands' },
  cap_67: { bg: '#2a355f', fg: '#ffd84d', accent: '#7cf6ff', world: 'cap', equipped: 'cap', layer: 'head' },
  shirt_67: { bg: '#2a355f', fg: '#7cf6ff', accent: '#ffd84d', world: 'shirt', equipped: 'shirt', layer: 'body' },
  sneakers_67: { bg: '#2a355f', fg: '#e8eefc', accent: '#ffd84d', world: 'shoes', equipped: 'shoes', layer: 'feet' },
  enzotella_big: { bg: '#4a2a16', fg: '#7a4a2a', world: 'enzotella_pot', equipped: 'enzotella_pot', layer: null },
  enzotella_medium: { bg: '#4a2a16', fg: '#7a4a2a', world: 'enzotella_pot', equipped: 'enzotella_pot', layer: null },
  enzotella_small: { bg: '#4a2a16', fg: '#7a4a2a', world: 'enzotella_pot', equipped: 'enzotella_pot', layer: null },
  headphone: { bg: '#243044', fg: '#8fd3ff', accent: '#d7f2ff', world: 'headphone', equipped: 'headphone', layer: 'head' },
  flying_cape: { bg: '#7a2f3a', fg: '#d85a5a', accent: '#ffd36a', world: 'cape', equipped: 'cape', layer: 'body' },
  smart_watch: { bg: '#2b3a4a', fg: '#d8e4f0', accent: '#7cf6ff', world: 'watch', equipped: 'watch', layer: 'hands', icon: 'custom', iconWorld: 'watch_icon' },
  wine_cup: { bg: '#2a1a2a', fg: '#d4c8b8', accent: '#8a1e4a', world: 'wine_cup', equipped: 'wine_cup', layer: null },
};

function loadContract() {
  if (existsSync(CORE_ITEMS_PATH)) return JSON.parse(readFileSync(CORE_ITEMS_PATH, 'utf8'));
  return { source: 'fallback', items: Object.keys(VISUAL_HINTS).map((id) => ({ id, visual: {
    icon: `assets/items/${id}/icon.png`,
    world: `assets/items/${id}/world.png`,
    equipped: `assets/items/${id}/equipped.png`,
  }})) };
}

function draw67Mark(c, x, y, fg, accent, s = 1) {
  s = Math.max(1, Math.round(s));
  // "6"
  c.rect(x, y, s, 6 * s, fg);
  c.rect(x + s, y, 3 * s, s, fg);
  c.rect(x + 3 * s, y + s, s, 2 * s, fg);
  c.rect(x + s, y + 3 * s, 2 * s, s, accent || fg);
  c.rect(x + s, y + 5 * s, 3 * s, s, fg);
  c.rect(x + 3 * s, y + 4 * s, s, s, fg);
  // "7"
  const x7 = x + 5 * s;
  c.rect(x7, y, 4 * s, s, fg);
  c.rect(x7 + 3 * s, y + s, s, 4 * s, fg);
  c.rect(x7, y + 5 * s, 4 * s, s, fg);
  c.rect(x7, y + 3 * s, 3 * s, s, accent || fg);
}


function readPngRgba(filePath) {
  const b = readFileSync(filePath);
  if (b.length < 24 || b[0] !== 137 || b[1] !== 80) throw new Error('invalid PNG');
  let pos = 8;
  let width = 0, height = 0, bitDepth = 0, colorType = 0, interlace = 0;
  const chunks = [];
  while (pos + 8 <= b.length) {
    const len = b.readUInt32BE(pos); pos += 4;
    const type = b.toString('ascii', pos, pos + 4); pos += 4;
    const data = b.subarray(pos, pos + len); pos += len;
    pos += 4;
    if (type === 'IHDR') {
      width = data.readUInt32BE(0); height = data.readUInt32BE(4);
      bitDepth = data[8]; colorType = data[9]; interlace = data[12];
    } else if (type === 'IDAT') chunks.push(data);
    else if (type === 'IEND') break;
  }
  if (interlace !== 0 || bitDepth !== 8 || (colorType !== 6 && colorType !== 2)) throw new Error('unsupported PNG');
  const channels = colorType === 6 ? 4 : 3;
  const raw = inflateSync(Buffer.concat(chunks));
  const stride = width * channels;
  const out = Buffer.alloc(width * height * 4);
  const paeth = (a,b2,c)=>{const p=a+b2-c,pa=Math.abs(p-a),pb=Math.abs(p-b2),pc=Math.abs(p-c); return pa<=pb&&pa<=pc?a:(pb<=pc?b2:c);};
  const row = Buffer.alloc(stride);
  const prev = Buffer.alloc(stride);
  let i = 0;
  for (let y=0;y<height;y++){
    const filter = raw[i++];
    for (let x=0;x<stride;x++){
      const val = raw[i++] || 0;
      const a = x>=channels ? row[x-channels] : 0;
      const b2 = prev[x];
      const c = x>=channels ? prev[x-channels] : 0;
      let recon = val;
      if (filter===1) recon = (val + a) & 255;
      else if (filter===2) recon = (val + b2) & 255;
      else if (filter===3) recon = (val + Math.floor((a+b2)/2)) & 255;
      else if (filter===4) recon = (val + paeth(a,b2,c)) & 255;
      row[x]=recon;
    }
    for (let x=0;x<width;x++){
      const si = x*channels; const di = (y*width + x)*4;
      out[di]=row[si]; out[di+1]=row[si+1]; out[di+2]=row[si+2]; out[di+3]=channels===4?row[si+3]:255;
    }
    prev.set(row);
  }
  return { width, height, data: out };
}
function pose(frame) {
  if (frame.startsWith('walk_')) return { y: 0, step: frame==='walk_1'||frame==='walk_3'?1:frame==='walk_2'?-1:0, crouch:false };
  if (frame.startsWith('run_')) return { y: 0, step: frame==='run_1'||frame==='run_3'?2:frame==='run_2'?-2:0, crouch:false };
  if (frame === 'idle_1') return { y: -1, step: 0, crouch:false };
  if (frame === 'crouch_0') return { y: 2, step: 0, crouch:true };
  if (frame === 'jump_rise_0') return { y: -3, step: 0, crouch:false };
  if (frame === 'jump_fall_0' || frame === 'dash_0') return { y: -1, step: 1, crouch:false };
  if (frame.startsWith('fly_')) return { y: -2, step: frame==='fly_1'?1:0, crouch:false };
  if (frame.startsWith('swim_')) return { y: -1, step: frame==='swim_1'?1:-1, crouch:false };
  if (frame === 'dying_0' || frame === 'dead_0') return { y: 2, step: 0, crouch:true };
  return { y: 0, step: 0, crouch:false };
}

function drawWineCup(c, x, y, w, h) {
  // Simple wine cup: clean pixel shapes.
  const base = 20;
  const scale = Math.max(1, Math.floor(Math.min(w, h) / base));
  const ox = Math.round(x + (w - base * scale) / 2);
  const oy = Math.round(y + (h - base * scale) / 2);
  const px = (dx, dy, col) => c.rect(ox + dx * scale, oy + dy * scale, scale, scale, col);

  const outline = '#5a2a2a';
  const glass = '#e8ddd2';
  const wine = '#a02040';
  const wineDark = '#7a1830';
  const shine = '#ffffff';

  // Bowl (curvier profile)
  const rows = [
    [2, 5, 14],
    [3, 4, 15],
    [4, 4, 15],
    [5, 4, 15],
    [6, 5, 14],
    [7, 5, 14],
    [8, 6, 13],
    [9, 6, 13],
    [10, 7, 12],
    [11, 8, 11],
    [12, 9, 10],
  ];
  for (const [yy, l, r] of rows) {
    px(l - 1, yy, outline);
    px(r + 1, yy, outline);
    for (let xx = l; xx <= r; xx++) {
      if (yy <= 3) px(xx, yy, glass);
      else if (xx === r || (xx === r - 1 && yy >= 7)) px(xx, yy, wineDark);
      else px(xx, yy, wine);
    }
  }
  // Rim top
  for (let xx = 4; xx <= 15; xx++) px(xx, 2, outline);
  // Bowl bottom
  px(9, 13, outline);
  px(10, 13, outline);

  // Reflection
  px(6, 5, shine);
  px(6, 6, shine);
  px(6, 7, shine);
  px(7, 8, shine);

  // Stem
  px(9, 14, outline); px(10, 14, outline);
  px(9, 15, outline); px(10, 15, outline);
  px(9, 16, outline); px(10, 16, outline);

  // Base (wider foot)
  for (let xx = 5; xx <= 14; xx++) px(xx, 17, outline);
  for (let xx = 6; xx <= 13; xx++) px(xx, 17, glass);
}

function drawChocolatePot(c, x, y, w, h) {
  // User-designed Enzotella sprite (32x32 base), scaled to requested size.
  const base = 32;
  const scale = Math.max(1, Math.floor(Math.min(w, h) / base));
  const sw = base * scale;
  const sh = base * scale;
  const ox = Math.round(x + (w - sw) / 2);
  const oy = Math.round(y + (h - sh) / 2);
  const px = [
    [],
    [],
    [[6,2,"#c7373d"],[8,16,"#e85a5f"],[24,2,"#c7373d"]],
    [[6,2,"#c7373d"],[8,16,"#e85a5f"],[24,2,"#c7373d"]],
    [[6,20,"#c7373d"]],
    [[6,20,"#c7373d"]],
    [[6,20,"#8f1f24"]],
    [[6,20,"#8f1f24"]],
    [[5,1,"#4a2812"],[6,2,"#4a2a16"],[8,16,"#9b5b34"],[24,2,"#4a2a16"],[26,1,"#4a2812"]],
    [[5,1,"#4a2812"],[6,2,"#4a2a16"],[8,16,"#9b5b34"],[24,2,"#4a2a16"],[26,1,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#6b3a1c"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#6b3a1c"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#4a2814"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#4a2814"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#4a2a16"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#4a2a16"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#ffffff"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#ffffff"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,2,"#f3e7d3"],[10,4,"#5a2f18"],[14,2,"#f3e7d3"],[16,6,"#5a2f18"],[22,2,"#f3e7d3"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,2,"#f3e7d3"],[10,4,"#5a2f18"],[14,2,"#f3e7d3"],[16,6,"#5a2f18"],[22,2,"#f3e7d3"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,2,"#f3e7d3"],[10,2,"#5a2f18"],[12,2,"#c83a3a"],[14,2,"#f3e7d3"],[16,2,"#c83a3a"],[18,2,"#f3e7d3"],[20,2,"#5a2f18"],[22,2,"#f3e7d3"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,2,"#f3e7d3"],[10,2,"#5a2f18"],[12,2,"#c83a3a"],[14,2,"#f3e7d3"],[16,2,"#c83a3a"],[18,2,"#f3e7d3"],[20,2,"#5a2f18"],[22,2,"#f3e7d3"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#cdbb9b"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#cdbb9b"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#4a2a16"],[24,3,"#4a2812"]],
    [[5,3,"#4a2812"],[8,16,"#4a2a16"],[24,3,"#4a2812"]],
    [[5,22,"#4a2812"]],
    [[5,22,"#4a2812"]],
    [[5,1,"#4a2812"],[6,20,"#4a2a16"],[26,1,"#4a2812"]],
    [[5,1,"#4a2812"],[6,20,"#4a2a16"],[26,1,"#4a2812"]],
    [[5,1,"#4a2812"],[6,20,"#4a2a16"],[26,1,"#4a2812"]],
    [],
  ];
  for (let py = 0; py < px.length; py++) {
    for (const [rx, rw, col] of px[py]) {
      c.rect(ox + rx * scale, oy + py * scale, rw * scale, scale, col);
    }
  }
}

function drawGunAK47(c, x, y, opts = {}) {
  // Enzotella Gun: simplified side view pointing to +x. Anchor (x,y) is top-left of body.
  const body = opts.wood || '#d8dce2';
  const bodyLight = opts.woodLight || '#ffffff';
  const bodyDark = opts.metalDark || '#8a9098';
  const metal = opts.metal || '#555b63';
  const choc = '#3a2416';
  const chocLight = '#6b4528';
  const label = '#f2d27a';

  // Body (tinted by equipment color 1)
  c.rect(x + 0, y + 2, 10, 3, body);
  c.rect(x + 0, y + 2, 10, 1, bodyLight);
  c.rect(x + 0, y + 4, 10, 1, bodyDark);
  // Grip
  c.rect(x + 6, y + 5, 2, 3, '#2a2a2a');
  c.rect(x + 6, y + 5, 1, 2, '#555555');
  // Enzotella canister
  c.rect(x + 2, y + 0, 5, 2, choc);
  c.rect(x + 2, y + 0, 5, 1, chocLight);
  c.rect(x + 3, y + 1, 3, 1, label);
  c.rect(x + 2, y - 1, 5, 1, metal);
  // Barrel (short, fits 32px frame)
  c.rect(x + 10, y + 2, 4, 2, metal);
  c.rect(x + 10, y + 3, 4, 1, '#3f454d');
  c.rect(x + 13, y + 2, 1, 2, chocLight);
}

function drawMoggerGun(c, x, y, opts = {}) {
  // Mogger Gun: simplified futuristic side view pointing to +x. Anchor (x,y) is top-left of body.
  const body = opts.wood || '#d7dde6';
  const bodyLight = opts.woodLight || '#ffffff';
  const bodyDark = opts.metalDark || '#7f8a97';
  const metal = opts.metal || '#4f5966';
  const glow = opts.accent || '#7cf6ff';
  const dark = '#2a313a';

  // Main body (tinted by equipment color 1)
  c.rect(x + 0, y + 2, 10, 3, body);
  c.rect(x + 0, y + 2, 10, 1, bodyLight);
  c.rect(x + 0, y + 4, 10, 1, bodyDark);
  // Rear cap
  c.rect(x + 0, y + 1, 2, 4, metal);
  c.rect(x + 0, y + 2, 1, 2, glow);
  // Grip
  c.rect(x + 6, y + 5, 2, 3, dark);
  c.rect(x + 6, y + 5, 1, 2, metal);
  // Energy core
  c.rect(x + 2, y + 0, 5, 2, dark);
  c.rect(x + 2, y + 0, 5, 1, metal);
  c.rect(x + 3, y + 1, 3, 1, glow);
  c.rect(x + 2, y - 1, 5, 1, bodyDark);
  // Barrel
  c.rect(x + 10, y + 2, 5, 2, metal);
  c.rect(x + 10, y + 2, 5, 1, bodyDark);
  c.rect(x + 14, y + 2, 1, 2, glow);
  // Under rail
  c.rect(x + 9, y + 4, 3, 1, dark);
}

function icon(bg, fg, accent = null, worldKind = null) {
  const c = new Canvas(32, 32);
  if (worldKind !== 'watch_icon' && worldKind !== 'enzotella_pot' && worldKind !== 'wine_cup') {
    c.rect(0, 0, 32, 32, P.outline); c.rect(1, 1, 30, 30, bg); c.rect(2, 2, 28, 2, '#ffffff33');
  }
  if (worldKind === 'enzotella_pot') {
    drawChocolatePot(c, 0, 0, 32, 32);
  } else if (worldKind === 'wine_cup') {
    drawWineCup(c, 0, 0, 32, 32);
  } else if (worldKind === 'headphone') {
    // Headband
    c.rect(10, 8, 12, 2, fg);
    c.rect(9, 9, 2, 5, fg);
    c.rect(21, 9, 2, 5, fg);
    c.rect(10, 7, 12, 1, accent || '#ffffff66');
    // Ear cups
    c.rect(7, 14, 5, 7, P.outline);
    c.rect(20, 14, 5, 7, P.outline);
    c.rect(8, 15, 3, 5, fg);
    c.rect(21, 15, 3, 5, fg);
    c.rect(9, 16, 1, 3, accent || '#ffffff88');
    c.rect(22, 16, 1, 3, accent || '#ffffff88');
    // Small connector
    c.rect(12, 20, 2, 2, fg);
    c.rect(18, 20, 2, 2, fg);
  } else if (worldKind === 'watch_icon') {
    // Watch icon: strap + rounded case + face + big black center dot
    c.rect(0, 0, 32, 32, 'transparent');
    // straps
    c.rect(13, 2, 6, 6, fg);
    c.rect(13, 24, 6, 6, fg);
    c.rect(14, 3, 4, 4, '#ffffff22');
    c.rect(14, 25, 4, 4, '#ffffff22');
    // case
    c.rect(9, 8, 14, 16, P.outline);
    c.rect(10, 9, 12, 14, fg);
    c.rect(10, 9, 12, 1, '#ffffff44');
    // face
    c.rect(12, 11, 8, 10, '#2f4a63');
    c.rect(13, 12, 6, 8, '#4a6f91');
    // big black dot center
    c.rect(14, 14, 4, 4, '#000000');
    // crown
    c.rect(23, 14, 2, 4, fg);
    c.rect(24, 14, 1, 4, P.outline);
  } else {
    c.rect(10, 8, 12, 16, fg); c.rect(12, 10, 8, 12, bg); c.rect(15, 6, 2, 20, '#ffffff55');
  }
  if (accent && worldKind !== 'headphone' && worldKind !== 'watch_icon' && worldKind !== 'wine_cup' && worldKind !== 'enzotella_gun' && worldKind !== 'mogger_gun') draw67Mark(c, 11, 22, fg, accent);
  return c;
}

function worldSprite(kind, fg, accent = null) {
  if (kind === 'enzotella_pot') {
    const c = new Canvas(16, 16);
    drawChocolatePot(c, 0, 0, 16, 16);
    return c;
  }
  if (kind === 'wine_cup') {
    const c = new Canvas(20, 20);
    drawWineCup(c, 0, 0, 20, 20);
    return c;
  }
  const c = new Canvas(20, 20);
  if (kind === 'blade' || kind === 'blade67') {
    c.rect(9, 2, 2, 14, fg); c.rect(6, 14, 8, 2, P.wood); c.rect(9, 16, 2, 2, P.woodLight);
    if (kind === 'blade67' && accent) c.rect(8, 5, 4, 2, accent);
  } else if (kind === 'bow') {
    c.rect(8, 3, 2, 14, P.wood); c.rect(10, 4, 3, 2, P.woodLight); c.rect(10, 14, 3, 2, P.woodLight); c.rect(12, 6, 1, 8, '#ffffff66');
  } else if (kind === 'plate') {
    c.rect(5, 4, 10, 12, fg); c.rect(6, 5, 8, 10, '#8a95a8'); c.rect(9, 6, 2, 8, '#ffffff44');
  } else if (kind === 'gem') {
    c.rect(9, 4, 2, 2, fg); c.rect(8, 6, 4, 6, fg); c.rect(9, 12, 2, 3, P.gold); c.rect(9, 7, 2, 4, '#ffffff55');
  } else if (kind === 'bottle') {
    c.rect(8, 7, 4, 9, fg); c.rect(9, 4, 2, 3, '#d8f0ff'); c.rect(8, 6, 4, 2, P.outline); c.rect(9, 9, 2, 5, '#ffffff44');
  } else if (kind === 'gun' || kind === 'enzotella_gun') {
    // Enzotella gun world sprite
    drawGunAK47(c, 0, 6);
  } else if (kind === 'mogger_gun') {
    drawMoggerGun(c, 0, 6, { accent: accent || '#7cf6ff' });
  } else if (kind === 'cap') {
    c.rect(4, 10, 12, 4, fg); c.rect(6, 7, 8, 4, fg); c.rect(13, 11, 4, 2, accent || '#ffffff88');
  } else if (kind === 'headphone') {
    // Headband
    c.rect(6, 6, 8, 2, fg);
    c.rect(5, 7, 2, 5, fg);
    c.rect(13, 7, 2, 5, fg);
    c.rect(6, 5, 8, 1, accent || '#ffffff55');
    // Ear cups
    c.rect(4, 11, 4, 6, fg);
    c.rect(12, 11, 4, 6, fg);
    c.rect(5, 12, 2, 4, accent || '#ffffff88');
    c.rect(13, 12, 2, 4, accent || '#ffffff88');
  } else if (kind === 'cape') {
    c.rect(6, 5, 8, 2, fg);
    c.rect(5, 7, 10, 10, fg);
    c.rect(4, 9, 2, 7, fg);
    c.rect(14, 9, 2, 7, fg);
    c.rect(7, 8, 6, 8, accent || '#ffffff33');
    c.rect(6, 16, 2, 2, fg);
    c.rect(12, 16, 2, 2, fg);
  } else if (kind === 'shirt') {
    c.rect(6, 5, 8, 10, fg); c.rect(4, 6, 2, 5, fg); c.rect(14, 6, 2, 5, fg); c.rect(8, 8, 4, 4, accent || '#ffffff33');
  } else if (kind === 'shoes') {
    c.rect(4, 12, 6, 4, fg); c.rect(10, 12, 6, 4, fg); c.rect(5, 11, 4, 1, fg); c.rect(11, 11, 4, 1, fg);
  } else if (kind === 'watch') {
    // watch band (line) + thicker center (watch face)
    c.rect(4, 10, 12, 1, fg);
    c.rect(8, 8, 4, 5, fg);
    c.rect(9, 9, 2, 3, accent || '#7cf6ff');
  } else { c.rect(6, 6, 8, 8, fg); }
  if (accent && (kind === 'cap' || kind === 'shirt')) draw67Mark(c, 5, 1, fg, accent);
  return c;
}

function drawEquippedAt(c, ox, frame, kind, fg, accent = null) {
  const p = pose(frame);
  const y = p.y; const bodyY = 14 + y; const headY = 6 + y; const fy = 29;
  const attack = frame.startsWith('attack_') || frame === 'kick_0' || frame === 'cast_0';
  const armX = frame === 'attack_3_0' ? 25 : frame === 'attack_2_0' ? 24 : frame === 'attack_1_0' || frame === 'cast_0' ? 23 : 22;
  if (kind === 'blade' || kind === 'blade67') {
    c.rect(ox + armX, bodyY - 2 + (attack ? 0 : 2), 2, 14, fg);
    c.rect(ox + armX - 2, bodyY + 10, 6, 2, P.wood);
    if (kind === 'blade67' && accent) c.rect(ox + armX - 1, bodyY + 2, 4, 2, accent);
  } else if (kind === 'bow') {
    c.rect(ox + armX, bodyY, 2, 14, P.wood); c.rect(ox + armX + 2, bodyY + 2, 2, 2, P.woodLight); c.rect(ox + armX + 2, bodyY + 10, 2, 2, P.woodLight);
  } else if (kind === 'gun' || kind === 'enzotella_gun' || kind === 'mogger_gun') {
    const drawGun = (gx, gy) => (kind === 'mogger_gun' ? drawMoggerGun(c, gx, gy, { accent: accent || '#7cf6ff' }) : drawGunAK47(c, gx, gy));
    if (attack) {
      drawGun(ox + armX - 6, bodyY - 1);
    } else if (p.crouch) {
      drawGun(ox + 12 + (p.lean || 0), bodyY - 2);
    } else {
      drawGun(ox + 12 + (p.lean || 0), bodyY - 1);
    }
  } else if (kind === 'cap') {
    c.rect(ox + 9, headY, 14, 4, fg); c.rect(ox + 7, headY + 3, 18, 3, fg);
    if (accent) c.rect(ox + 20, headY + 4, 5, 1, accent);
  } else if (kind === 'headphone') {
    // Headband over hair/head, sized to fit humanoid head.
    const hx = ox + 11;
    c.rect(hx - 1, headY - 2, 12, 2, fg);
    c.rect(hx, headY - 3, 10, 1, fg);
    c.rect(hx + 1, headY - 2, 8, 1, accent || '#ffffff55');
    c.rect(hx - 2, headY - 1, 2, 5, fg);
    c.rect(hx + 10, headY - 1, 2, 5, fg);
    c.rect(hx - 3, headY + 3, 4, 5, fg);
    c.rect(hx + 9, headY + 3, 4, 5, fg);
    c.rect(hx - 2, headY + 4, 2, 3, accent || '#f2f2f2');
    c.rect(hx + 10, headY + 4, 2, 3, accent || '#f2f2f2');
  } else if (kind === 'cape') {
    // Cape behind body (overlay drawn behind character): shoulders + side/back drape.
    const capeTop = bodyY - 2;
    const capeBottom = p.crouch ? bodyY + 13 : (frame.startsWith('fly_') ? bodyY + 17 : bodyY + 15);
    // collar/shoulders
    c.rect(ox + 8, capeTop, 16, 2, fg);
    c.rect(ox + 7, capeTop + 1, 2, 2, fg);
    c.rect(ox + 23, capeTop + 1, 2, 2, fg);
    // main drape (wider than torso so it peeks out behind)
    c.rect(ox + 6, capeTop + 2, 20, capeBottom - (capeTop + 2), fg);
    c.rect(ox + 5, capeTop + 4, 2, capeBottom - (capeTop + 5), fg);
    c.rect(ox + 25, capeTop + 4, 2, capeBottom - (capeTop + 5), fg);
    // inner fold (same color family)
    c.rect(ox + 11, capeTop + 3, 10, Math.max(4, capeBottom - (capeTop + 6)), fg);
    // bottom hem
    c.rect(ox + 5, capeBottom - 2, 3, 2, fg);
    c.rect(ox + 24, capeBottom - 2, 3, 2, fg);
    c.rect(ox + 7, capeBottom - 1, 18, 1, fg);
  } else if (kind === 'shirt' || kind === 'plate') {
    c.rect(ox + 10, bodyY, 12, p.crouch ? 7 : 10, fg);
    c.rect(ox + 7, bodyY + 1, 3, p.crouch ? 4 : 7, fg);
    c.rect(ox + 22, bodyY + 1, 3, p.crouch ? 4 : 7, fg);
    if (accent) c.rect(ox + 13, bodyY + 2, 6, 3, accent);
  } else if (kind === 'shoes') {
    if (frame !== 'dying_0' && frame !== 'dead_0') {
      const step = p.step || 0;
      const crouch = !!p.crouch;
      const fly = frame.startsWith('fly_');
      const rise = frame === 'jump_rise_0';
      const fall = frame === 'jump_fall_0' || frame === 'dash_0';
      const swim = frame.startsWith('swim_');
      const baseY = crouch ? 30 : 29;
      // Follow the same step convention as the base humanoid feet (left/front and right/back alternate).
      const lx = ox + 9 + step;
      const rx = ox + 17 - step;
      const ly = baseY + (rise ? 1 : 0) + (fall ? 0 : 0) + (swim ? 1 : 0);
      const ry = baseY + (rise ? 0 : 0) + (fall ? 1 : 0) + (swim ? 0 : 0);
      const lLift = fly ? -2 : (rise ? -1 : 0);
      const rLift = fly ? 0 : (fall ? -1 : 0);
      const drawSneaker = (x, y) => {
        // sneaker body over the foot
        c.rect(x, y, 6, 2, fg);
        c.rect(x - 1, y + 1, 1, 1, fg); // heel/toe hint
        c.rect(x + 6, y + 1, 1, 1, fg);
        // upper/ankle
        c.rect(x + 1, y - 1, 4, 1, fg);
        // sole line
        c.rect(x, y + 2, 6, 1, fg);
      };
      drawSneaker(lx, ly + lLift);
      drawSneaker(rx, ry + rLift);
    }
  } else if (kind === 'watch') {
    if (frame !== 'dying_0' && frame !== 'dead_0' && !frame.startsWith('walk_') && !frame.startsWith('crawl_') && !frame.startsWith('crouch_')) {
      const wy = 14 + (p.y || 0) + 5;
      c.rect(ox + 22, wy, 2, 1, fg);
    }
  } else if (kind === 'gem') {
    c.rect(ox + 15, bodyY + 9, 2, 2, fg);
  }
}

function equippedSprite(kind, fg, accent = null) {
  const c = new Canvas(32, 32);
  drawEquippedAt(c, 0, 'idle_0', kind, fg, accent);
  return c;
}

function humanoidOverlaySheet(kind, fg, accent = null) {
  const c = new Canvas(32 * HUMANOID_FRAMES.length, 32);
  HUMANOID_FRAMES.forEach((frame, i) => drawEquippedAt(c, i * 32, frame, kind, fg, accent));
  return c;
}

function scaleCanvas(src, w, h) {
  const out = new Canvas(w, h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const sx = Math.min(src.w - 1, Math.floor((x * src.w) / w));
      const sy = Math.min(src.h - 1, Math.floor((y * src.h) / h));
      const i = (sy * src.w + sx) * 4;
      out.set(x, y, [src.data[i], src.data[i + 1], src.data[i + 2], src.data[i + 3]]);
    }
  }
  return out;
}

function cropCanvas(src, x, y, w, h) {
  const out = new Canvas(w, h);
  out.blit(src, -x, -y);
  return out;
}

function blitCanvas(dst, src, ox, oy) {
  dst.blit(src, ox, oy);
}

function humanoidRigOverlaySheet(kind, fg, accent = null) {
  // Build a matrix-layout overlay aligned to the humanoid rig sheet (Enzo/Valentina share layout).
  const rigPath = join(ROOT, 'assets/entities/enzo/rig.json');
  if (!existsSync(rigPath)) return humanoidOverlaySheet(kind, fg, accent);
  const rig = JSON.parse(readFileSync(rigPath, 'utf8'));
  const atlas = rig.atlas || {};
  const states = rig.states || atlas.states || {};
  const order = atlas.statesOrder || Object.keys(states);
  const w = atlas.width || 432;
  const h = atlas.height || 2048;
  const c = new Canvas(w, h);

  // Shoes: derive exact per-frame overlay from the base shoes layer (2 colors: equipment + black line below).
  if (kind === 'shoes') {
    const shoesPath = join(ROOT, 'assets/entities/enzo/layers/shoes.png');
    if (existsSync(shoesPath)) {
      const src = readPngRgba(shoesPath);
      const W = Math.min(w, src.width);
      const H = Math.min(h, src.height);
      const frameRects = [];
      for (const stateName of order) {
        const st = states[stateName];
        if (!st) continue;
        for (const fr of (st.frames || [])) frameRects.push({ x: fr.x || 0, y: fr.y || 0, w: fr.w || 64, h: fr.h || 64 });
      }
      const frameOf = (px, py) => {
        for (let i = 0; i < frameRects.length; i++) {
          const r = frameRects[i];
          if (px >= r.x && px < r.x + r.w && py >= r.y && py < r.y + r.h) return r;
        }
        return null;
      };
      const sameFrame = (a, b) => a && b && a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
      for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
          const a = src.data[(y * src.width + x) * 4 + 3];
          if (a > 0) c.set(x, y, [255, 255, 255, 255]);
        }
      }
      for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
          const a = src.data[(y * src.width + x) * 4 + 3];
          if (a > 0) {
            const below = y + 1;
            if (below < H && src.data[(below * src.width + x) * 4 + 3] === 0) {
              const fr = frameOf(x, y);
              const frb = frameOf(x, below);
              if (!fr || sameFrame(fr, frb)) c.set(x, below, [0, 0, 0, 255]);
            }
          }
        }
      }
      return c;
    }
  }

  for (const stateName of order) {
    const st = states[stateName];
    if (!st) continue;
    const frames = st.frames || [];
    for (const fr of frames) {
      const frameName = fr.name || stateName;
      const frameCanvas = drawEquippedAtRigFrame(fr.w || 64, fr.h || 64, stateName, frameName, kind, fg, accent);
      blitCanvas(c, frameCanvas, fr.x || 0, fr.y || 0);
    }
  }
  return c;
}

function drawEquippedAtRigFrame(fw, fh, stateName, frameName, kind, fg, accent = null) {
  // Draw in canonical humanoid space, then adapt to the state's frame size
  // using the same transforms as the humanoid rig generator.
  const isLow = typeof frameName === 'string' && (frameName.startsWith('crouch') || frameName.startsWith('crawl'));
  const LOW_FRAME_W = 54;
  const LOW_CONTENT_H = 14;
  const CROUCH_FRAME_H = 16;

  if (isLow) {
    const ch = CROUCH_FRAME_H; // crouch/crawl both 16 in this rig
    const low = new Canvas(LOW_FRAME_W, ch);
    const dyOff = ch - LOW_CONTENT_H;
    const view = {
      rect: (x, y, w, h, color) => low.rect(x, y + dyOff, w, h, color),
      set: (x, y, color) => low.set(x, y + dyOff, color),
      clear: (x, y, w, h) => low.clear(x, y + dyOff, w, h),
    };
    const crawl = frameName.startsWith('crawl');
    const crouch = frameName.startsWith('crouch');
    const headX = crawl ? 28 : 27;
    const headY = 0;
    const bodyY = crawl ? 5 : 4;
    const dx = 0;
    const c = view;

    if (kind === 'headphone') {
      const hx = dx + headX;
      const hy = headY;
      const border = '#111111';
      // top band (thin line)
      c.rect(hx + 1, hy - 2, 8, 1, border);
      c.rect(hx - 1, hy - 1, 1, 5, border);
      c.rect(hx + 10, hy - 1, 1, 5, border);
      c.rect(hx - 2, hy + 3, 3, 4, border);
      c.rect(hx + 9, hy + 3, 3, 4, border);
      c.rect(hx - 1, hy + 3, 1, 4, fg);
      c.rect(hx + 10, hy + 3, 1, 4, fg);
      c.rect(hx - 1, hy + 4, 1, 2, '#d0d0d0');
      c.rect(hx + 10, hy + 4, 1, 2, '#d0d0d0');
    } else if (kind === 'cape') {
      if (crawl) {
        const capeTop = headY + 2;
        const capeBottom = bodyY + 8;
        const capeBack = headX - 9;
        // Smooth cape trailing down toward the ground while crawling.
        for (let y = capeTop; y <= capeBottom; y++) {
          const t = (y - capeTop) / Math.max(1, capeBottom - capeTop);
          const w = Math.round(10 + t * 4);
          const x0 = dx + capeBack - Math.round(t * 2);
          c.rect(x0, y, w, 1, fg);
          if (y > capeTop && y < capeBottom) {
            c.rect(x0 + 1, y, Math.max(1, w - 2), 1, fg);
          }
        }
      } else {
        const capeTop = bodyY - 1;
        const capeBottom = bodyY + 8;
        const border = '#555555';
        c.rect(dx + headX - 9, capeTop, 12, capeBottom - capeTop + 1, border);
        c.rect(dx + headX - 8, capeTop + 1, 10, capeBottom - capeTop - 1, fg);
        c.rect(dx + headX - 6, capeTop + 2, 7, Math.max(2, capeBottom - (capeTop + 4)), accent || '#9a9a9a');
        c.rect(dx + headX - 5, capeTop + 3, 5, Math.max(1, capeBottom - (capeTop + 6)), fg);
      }
    } else if (kind === 'shirt' || kind === 'plate') {
      c.rect(dx + 10, bodyY, 12, 7, fg);
      c.rect(dx + 7, bodyY + 1, 3, 4, fg);
      c.rect(dx + 22, bodyY + 1, 3, 4, fg);
      if (accent) c.rect(dx + 13, bodyY + 2, 6, 3, accent);
    } else if (kind === 'shoes') {
      if (frameName !== 'dying_0' && frameName !== 'dead_0') {
        c.rect(dx + 9, 12, 6, 3, fg); c.rect(dx + 17, 12, 6, 3, fg);
        if (accent) { c.rect(dx + 10, 13, 4, 1, accent); c.rect(dx + 18, 13, 4, 1, accent); }
      }
    } else if (kind === 'watch') {
      if (frameName !== 'dying_0' && frameName !== 'dead_0' && !frameName.startsWith('crawl_') && !frameName.startsWith('crouch_')) {
        if (!crawl) {
          c.rect(dx + 23, bodyY + 4, 2, 1, fg);
        }
      }
    } else if (kind === 'gun' || kind === 'enzotella_gun' || kind === 'mogger_gun') {
      if (frameName !== 'dying_0' && frameName !== 'dead_0') {
        const drawGun = (gx, gy) => (kind === 'mogger_gun' ? drawMoggerGun(c, gx, gy, { accent: accent || '#7cf6ff' }) : drawGunAK47(c, gx, gy));
        if (crawl) {
          // Hanging above shirt/back while crawling.
          drawGun(dx + 16, bodyY - 2);
        } else {
          // Hanging above shirt while crouching.
          drawGun(dx + 16, bodyY - 1);
        }
      }
    }

    if (fw === LOW_FRAME_W * 2 && fh === ch * 2) return low.scale2x();
    return scaleCanvas(low, fw, fh);
  }

  const src = new Canvas(32, 32);
  const crouch = stateName.startsWith('crouch') || stateName === 'crawl' || stateName === 'dying' || stateName === 'dead';
  const crawl = stateName.startsWith('crawl');
  const fly = stateName === 'fly';
  const swim = stateName.startsWith('swim');
  const climb = stateName === 'climb';
  const jumpRise = stateName === 'jump_rise' || stateName === 'jump';
  const jumpFall = stateName === 'jump_fall';
  const run = stateName.startsWith('run');
  const walk = stateName.startsWith('walk');

  // Use the real frame pose/gait so overlay follows sprite movement (same as hair).
  const pose = typeof poseFromFrame === 'function' ? poseFromFrame(frameName) : null;
  const gait = WALK_GAIT?.[frameName] || RUN_GAIT?.[frameName] || null;
  const bob = gait ? gait.bob : (pose?.bob ?? 0);
  const air = pose?.air ?? 0;
  let y = air + bob;
  let lean = gait ? gait.lean : (pose?.lean ?? 0);
  if (stateName === 'dash') lean = pose?.lean ?? 2;

  let bodyY = 14 + y;
  let headY = 6 + y;
  let headX = 11 + lean;
  const fy = 29;
  const frame = frameName;
  const attack = stateName.startsWith('attack_') || stateName === 'kick' || stateName === 'cast' || stateName.startsWith('swim_attack') || stateName === 'swim_kick' || stateName === 'swim_cast';
  const armX = stateName.includes('attack_3') ? 25 : stateName.includes('attack_2') ? 24 : (stateName.includes('attack_1') || stateName === 'cast' || stateName === 'swim_cast') ? 23 : 22;

  // Low-frame layouts use different coordinates (see humanoid.mjs drawLowLayer).
  if (crouch && !crawl) {
    headX = 27;
    headY = 0;
    bodyY = 4;
  } else if (stateName.startsWith('crawl')) {
    headX = 28;
    headY = 0;
    bodyY = 5;
  }

  // Draw at 32x32 local coordinates (same space as humanoid generator).
  const dx = 0;
  const dy = 0;
  const c = src;
  if (kind === 'blade' || kind === 'blade67') {
    c.rect(dx + armX, dy + bodyY - 2 + (attack ? 0 : 2), 2, 14, fg);
    c.rect(dx + armX - 2, dy + bodyY + 10, 6, 2, P.wood);
    if (kind === 'blade67' && accent) c.rect(dx + armX - 1, dy + bodyY + 2, 4, 2, accent);
  } else if (kind === 'bow') {
    c.rect(dx + armX, dy + bodyY, 2, 14, P.wood); c.rect(dx + armX + 2, dy + bodyY + 2, 2, 2, P.woodLight); c.rect(dx + armX + 2, dy + bodyY + 10, 2, 2, P.woodLight);
  } else if (kind === 'gun' || kind === 'enzotella_gun' || kind === 'mogger_gun') {
    if (frameName !== 'dying_0' && frameName !== 'dead_0') {
      const drawGun = (gx, gy) => (kind === 'mogger_gun' ? drawMoggerGun(c, gx, gy, { accent: accent || '#7cf6ff' }) : drawGunAK47(c, gx, gy));
      if (attack) {
        // Shooting uses punch frame: gun moves to the hand and covers the arm.
        drawGun(dx + armX - 6, dy + bodyY - 1);
      } else if (crawl) {
        drawGun(dx + 24, dy + bodyY - 1);
      } else if (crouch) {
        // Hanging above shirt on crouched body.
        drawGun(dx + 12 + lean, dy + bodyY - 2);
      } else {
        // Hanging above shirt/chest when not shooting (standing).
        drawGun(dx + 12 + lean, dy + bodyY + 3);
      }
    }
  } else if (kind === 'cap') {
    c.rect(dx + 9, dy + headY, 14, 4, fg); c.rect(dx + 7, dy + headY + 3, 18, 3, fg);
    if (accent) c.rect(dx + 20, dy + headY + 4, 5, 1, accent);
  } else if (kind === 'headphone') {
    // Headband + ear cups sized to fit the humanoid head (10px wide head).
    const hx = dx + headX;
    const hy = dy + headY;
    const border = '#111111';
    // top band (thin line)
    c.rect(hx + 1, hy - 2, 8, 1, border);
    // side bands
    c.rect(hx - 1, hy - 1, 1, 5, border);
    c.rect(hx + 10, hy - 1, 1, 5, border);
    // ear cups (small) with darker border
    c.rect(hx - 2, hy + 3, 3, 4, border);
    c.rect(hx + 9, hy + 3, 3, 4, border);
    c.rect(hx - 1, hy + 3, 1, 4, fg);
    c.rect(hx + 10, hy + 3, 1, 4, fg);
    c.rect(hx - 1, hy + 4, 1, 2, '#d0d0d0');
    c.rect(hx + 10, hy + 4, 1, 2, '#d0d0d0');
  } else if (kind === 'cape') {
    const border = '#555555';
    const inner = accent || '#9a9a9a';
    if (crawl) {
      // Horizontal crawl: cape trails behind the body.
      const capeTop = headY + 2;
      const capeBack = headX - 10;
      c.rect(dx + capeBack - 1, dy + capeTop, 18, 7, border);
      c.rect(dx + capeBack, dy + capeTop + 1, 16, 5, fg);
      c.rect(dx + capeBack + 2, dy + capeTop + 2, 12, 3, inner);
      c.rect(dx + capeBack + 4, dy + capeTop + 3, 8, 1, fg);
    } else if (crouch) {
      // Kneeling crouch: short cape behind compact torso.
      const capeTop = bodyY - 1;
      const capeBottom = bodyY + 8;
      c.rect(dx + headX - 9, dy + capeTop, 12, capeBottom - capeTop + 1, border);
      c.rect(dx + headX - 8, dy + capeTop + 1, 10, capeBottom - capeTop - 1, fg);
      c.rect(dx + headX - 6, dy + capeTop + 2, 7, Math.max(2, capeBottom - (capeTop + 4)), inner);
      c.rect(dx + headX - 5, dy + capeTop + 3, 5, Math.max(1, capeBottom - (capeTop + 6)), fg);
    } else {
      const capeTop = bodyY - 2;
      const capeBottom = bodyY + 15 + (fly ? 3 : 0) + (jumpFall ? 1 : 0);
      const sway = (stateName.startsWith('run') || stateName === 'dash' || fly) ? 1 : 0;
      // Simple smooth cape: narrow top, gradual flare, no side wings.
      for (let y = capeTop; y <= capeBottom; y++) {
        const t = (y - capeTop) / Math.max(1, capeBottom - capeTop);
        const half = Math.round(6 + t * 5); // 6..11
        const cx = dx + headX + 5 - sway + Math.round(t * 0.5);
        const x0 = cx - half;
        const w = half * 2;
        c.rect(x0, dy + y, w, 1, border);
        if (y > capeTop && y < capeBottom) {
          c.rect(x0 + 1, dy + y, Math.max(1, w - 2), 1, fg);
          if (y > capeTop + 2 && y < capeBottom - 1) {
            c.rect(x0 + 3, dy + y, Math.max(1, w - 6), 1, inner);
            c.rect(x0 + 4, dy + y, Math.max(1, w - 9), 1, fg);
          }
        }
      }
      // collar
      c.rect(dx + headX - 1 - sway, dy + capeTop, 12, 1, border);
      c.rect(dx + headX - sway, dy + capeTop + 1, 10, 1, fg);
    }
  } else if (kind === 'shirt' || kind === 'plate') {
    c.rect(dx + 10, dy + bodyY, 12, crouch ? 7 : 10, fg);
    c.rect(dx + 7, dy + bodyY + 1, 3, crouch ? 4 : 7, fg);
    c.rect(dx + 22, dy + bodyY + 1, 3, crouch ? 4 : 7, fg);
    if (accent) c.rect(dx + 13, dy + bodyY + 2, 6, 3, accent);
  } else if (kind === 'shoes') {
    if (stateName !== 'dying' && stateName !== 'dead') {
      c.rect(dx + 9, dy + fy, 6, 3, fg); c.rect(dx + 17, dy + fy, 6, 3, fg);
      if (accent) { c.rect(dx + 10, dy + fy + 1, 4, 1, accent); c.rect(dx + 18, dy + fy + 1, 4, 1, accent); }
    }
  } else if (kind === 'watch') {
    if (stateName !== 'dying' && stateName !== 'dead' && !stateName.startsWith('walk') && !stateName.startsWith('crawl') && !stateName.startsWith('crouch')) {
      const pose = typeof poseFromFrame === 'function' ? poseFromFrame(frameName) : null;
      const p = pose || {};
      const armR = p.armR || 0;
      const armL = p.armL || 0;
      const upR = !!p.armUpR;
      const upL = !!p.armUpL;
      const outR = !!p.armOutR;
      const outL = !!p.armOutL;
      // Draw watch on front arm (right side in side view)
      let wx = dx + 22 + lean;
      let wy = dy + bodyY + 5 + Math.max(-2, Math.min(2, armR));
      let horizontal = true; // perpendicular to vertical arm
      if (upR) { wx = dx + 22 + lean; wy = dy + bodyY - 2; horizontal = true; }
      else if (outR) { wx = dx + 24 + lean; wy = dy + bodyY + 2; horizontal = false; }
      else if (stateName.startsWith('attack_') || stateName === 'kick' || stateName === 'cast' || stateName.startsWith('swim_attack') || stateName === 'swim_kick' || stateName === 'swim_cast') {
        // Horizontal arm: watch is a vertical band around the wrist.
        wx = dx + armX + 2;
        wy = dy + bodyY + 1;
        horizontal = false;
      } else if (crawl) {
        wx = dx + 28 + (armR * 1); wy = dy + bodyY + 2; horizontal = true;
      } else if (crouch) {
        wx = dx + 22 + lean; wy = dy + bodyY + 4 + Math.max(-1, Math.min(1, armR)); horizontal = true;
      } else if (swim) {
        if (upR) { wx = dx + 22 + lean; wy = dy + bodyY - 1; horizontal = true; }
        else { wx = dx + 22 + lean; wy = dy + bodyY + 5 + Math.max(-2, Math.min(2, armR)); horizontal = true; }
      }
      if (horizontal) {
        // Vertical arm: horizontal band around arm.
        c.rect(wx - 1, wy, 4, 1, fg);
      } else {
        // Horizontal arm: vertical band around arm (long in Y to fit arm thickness).
        c.rect(wx, wy, 2, 3, fg);
      }
    }
  } else if (kind === 'gem') {
    c.rect(dx + 15, dy + bodyY + 9, 2, 2, fg);
  }

  // Apply same frame transform as humanoid rig.
  if (fw === 64 && fh === 64) return src.scale2x();
  if (fh < 64) {
    if (fh <= 32) {
      const cropped = cropCanvas(src, 0, 13, 32, 16);
      const scaled = scaleCanvas(cropped, 64, 32);
      const out = new Canvas(fw, fh);
      blitCanvas(out, scaled, Math.floor((fw - scaled.w) / 2), fh - scaled.h);
      return out;
    }
    const cropped = cropCanvas(src, 0, 8, 32, 24);
    return scaleCanvas(cropped, fw, fh);
  }
  return scaleCanvas(src, fw, fh);
}


function iconFromHumanoidOverlay(overlay, bg) {
  const rigPath = join(ROOT, 'assets/entities/enzo/rig.json');
  let frameW = 64, frameH = 64, srcX = 0, srcY = 0;
  if (existsSync(rigPath)) {
    const rig = JSON.parse(readFileSync(rigPath, 'utf8'));
    const atlas = rig.atlas || {};
    const states = rig.states || atlas.states || {};
    const idle = states.idle || {};
    const frame = (idle.frames || [])[0] || {};
    frameW = idle.frameW || 64;
    frameH = idle.frameH || 64;
    srcX = frame.x ?? 0;
    srcY = frame.y ?? 0;
  }
  // No background; use the standing overlay frame at humanoid-sprite scale.
  const c = new Canvas(32, 32);
  // Find visible bounds so the item fills the icon.
  let minX = frameW, minY = frameH, maxX = -1, maxY = -1;
  for (let yy = 0; yy < frameH; yy++) {
    for (let xx = 0; xx < frameW; xx++) {
      const sx = srcX + xx;
      const sy = srcY + yy;
      if (sx < 0 || sy < 0 || sx >= overlay.w || sy >= overlay.h) continue;
      const a = overlay.data[(sy * overlay.w + sx) * 4 + 3];
      if (!a) continue;
      if (xx < minX) minX = xx; if (xx > maxX) maxX = xx;
      if (yy < minY) minY = yy; if (yy > maxY) maxY = yy;
    }
  }
  if (maxX < minX) return c;
  const bw = maxX - minX + 1;
  const bh = maxY - minY + 1;
  const scale = Math.min(30 / bw, 30 / bh);
  const outW = bw * scale;
  const outH = bh * scale;
  const ox = Math.floor((32 - outW) / 2 - minX * scale);
  const oy = Math.floor((32 - outH) / 2 - minY * scale);
  for (let yy = minY; yy <= maxY; yy++) {
    for (let xx = minX; xx <= maxX; xx++) {
      const sx = srcX + xx;
      const sy = srcY + yy;
      const i = (sy * overlay.w + sx) * 4;
      const a = overlay.data[i + 3];
      if (!a) continue;
      const dx = ox + Math.floor(xx * scale);
      const dy = oy + Math.floor(yy * scale);
      const s = Math.max(1, Math.round(scale));
      for (let py = 0; py < s; py++) for (let px = 0; px < s; px++) {
        const tx = dx + px, ty = dy + py;
        if (tx >= 0 && tx < 32 && ty >= 0 && ty < 32) c.set(tx, ty, [overlay.data[i], overlay.data[i + 1], overlay.data[i + 2], a]);
      }
    }
  }
  return c;
}
export function buildItemAssets(opts = {}) {
  const force = opts.force ?? false;
  const stats = opts.stats ?? createStats();
  const cache = opts.cache ?? loadCache();
  const contract = loadContract();
  const files = [];
  const outputs = [];
  for (const item of contract.items || []) {
    const hint = VISUAL_HINTS[item.id] || { bg: '#444', fg: '#ddd', world: 'box', equipped: 'box', layer: null };
    const visual = item.visual || {};
    const dir = join(ROOT, 'assets/items', item.id);
    mkdirSync(join(dir, 'layers'), { recursive: true });
    const neutralTint = (item.id === 'headphone' || item.id === 'flying_cape');
    const equipFg = neutralTint
      ? (item.id === 'flying_cape' ? '#8a8a8a' : '#d8d8d8')
      : hint.fg;
    const equipAccent = neutralTint
      ? (item.id === 'flying_cape' ? '#6a6a6a' : '#f2f2f2')
      : (hint.accent || null);

    const hasOverlay = !!(hint.layer || item.slot);
    if (hasOverlay) {
      const layerRel = `assets/items/${item.id}/layers/humanoid_overlay.png`;
      const layerAbs = join(ROOT, layerRel);
      const overlayCanvas = existsSync(join(ROOT, 'assets/entities/enzo/rig.json'))
        ? humanoidRigOverlaySheet(hint.equipped || hint.world, equipFg, equipAccent)
        : humanoidOverlaySheet(hint.equipped || hint.world, equipFg, equipAccent);
      writePngIfChanged(layerAbs, overlayCanvas, stats, encodePng);
    }

    // One icon file used as both icon and world pickup.
    // For overlay items: colorful standing/idle first frame from humanoid overlay,
    // unless a custom icon is requested.
    let iconCanvas;
    if (hint.icon === 'custom') {
      iconCanvas = icon(hint.bg, hint.fg, hint.accent || null, hint.iconWorld || hint.world);
    } else if (hasOverlay) {
      const colorfulOverlay = existsSync(join(ROOT, 'assets/entities/enzo/rig.json'))
        ? humanoidRigOverlaySheet(hint.equipped || hint.world, hint.fg, hint.accent || null)
        : humanoidOverlaySheet(hint.equipped || hint.world, hint.fg, hint.accent || null);
      iconCanvas = iconFromHumanoidOverlay(colorfulOverlay, hint.bg);
    } else {
      iconCanvas = icon(hint.bg, hint.fg, hint.accent || null, hint.world);
    }
    const iconRel = visual.icon || `assets/items/${item.id}/icon.png`;
    const iconAbs = join(ROOT, iconRel);
    writePngIfChanged(iconAbs, iconCanvas, stats, encodePng);

    // Generate world sprite (pickup). Enzotella Gun uses explicit AK47 world sprite.
    if (item.id === 'enzotella_gun') {
      const worldRel = visual.world || `assets/items/${item.id}/world.png`;
      const worldAbs = join(ROOT, worldRel);
      const worldCanvas = worldSprite(hint.world, hint.fg, hint.accent || null);
      // Never overwrite the icon sprite (icon must remain overlay-derived).
      if (worldAbs !== iconAbs) writePngIfChanged(worldAbs, worldCanvas, stats, encodePng);
      const worldFile = join(ROOT, `assets/items/${item.id}/world.png`);
      if (worldFile !== iconAbs && worldFile !== worldAbs) writePngIfChanged(worldFile, worldCanvas, stats, encodePng);
    }

    writeJsonIfChanged(join(dir, 'manifest.json'), {
      framework: 'pixel-forge',
      id: item.id,
      generated: ['icon.png', ...(hasOverlay ? ['layers/humanoid_overlay.png'] : [])],
      slot: item.slot || null,
      layer: hint.layer || null,
    }, stats);
  }

  if (!opts.cache && typeof saveCache === 'function') saveCache(cache);
  return files;
}

export function validateItemAssets() {
  const contract = loadContract();
  const errors = [];
  for (const item of contract.items || []) {
    const visual = item.visual || {};
    for (const slot of ['icon', 'world']) {
      const rel = visual[slot] || `assets/items/${item.id}/${slot}.png`;
      const abs = join(ROOT, rel);
      if (!existsSync(abs)) errors.push(`item ${item.id}: missing ${slot} -> ${rel}`);
      else {
        const b = readFileSync(abs);
        if (b.length < 8 || b[0] !== 137 || b[1] !== 80) errors.push(`item ${item.id}: invalid PNG ${rel}`);
      }
    }
  }
  return errors;
}
