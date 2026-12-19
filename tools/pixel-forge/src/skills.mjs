import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Canvas, encodePng } from './png.mjs';
import { P } from './palette.mjs';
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
export const CORE_SKILLS_PATH = join(ROOT, 'assets/definitions/generated/skills.json');

const VISUAL_HINTS = {
  Jump: { icon: [P.grassDark, P.grassLight], particles: 'dust' },
  Dash: { icon: [P.stoneDark, P.stoneLight], particles: 'trail' },
  Fly: { icon: ['#3a7bd5', '#b8f7ff'], particles: 'aura' },
  Melee: { icon: [P.dirtDark, P.gold], particles: 'impact' },
  Mogging: { icon: ['#2f3f8f', '#5ef2ff'], entity: '#8aefff', particles: 'impact' },
  EnzotellaShot: { icon: [P.crateDark, P.woodLight], entity: P.crate, particles: 'splash' },
  Shout: { icon: ['#5b3a8a', P.white], particles: 'wave' },
  Kick: { icon: ['#6b4a2a', P.gold], particles: 'impact' },
};

function loadContract() {
  if (existsSync(CORE_SKILLS_PATH)) return JSON.parse(readFileSync(CORE_SKILLS_PATH, 'utf8'));
  return { source: 'fallback', skills: [] };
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

function icon(bg, fg) {
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, bg);
  c.rect(2, 2, 28, 2, '#ffffff44');
  c.rect(6, 14, 20, 4, fg);
  c.rect(14, 6, 4, 20, fg);
  c.rect(10, 10, 12, 12, '#00000022');
  return c;
}

function iconJump() {
  // Rabbit (jump): cute bunny head/ears on grass-like bg
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, '#6bcb77');
  c.rect(2, 2, 28, 3, '#ffffff44');
  // ears
  c.rect(10, 4, 4, 10, P.outline); c.rect(18, 4, 4, 10, P.outline);
  c.rect(11, 5, 2, 8, '#f5f5f5');  c.rect(19, 5, 2, 8, '#f5f5f5');
  c.rect(11, 6, 2, 5, '#ffb7c5');  c.rect(19, 6, 2, 5, '#ffb7c5');
  // head
  c.rect(8, 12, 16, 12, P.outline);
  c.rect(9, 13, 14, 10, '#f7f7f7');
  // eyes
  c.rect(12, 16, 2, 2, '#1a1a1a'); c.rect(18, 16, 2, 2, '#1a1a1a');
  c.rect(12, 16, 1, 1, '#ffffff'); c.rect(18, 16, 1, 1, '#ffffff');
  // nose/mouth
  c.rect(15, 19, 2, 1, '#ff9db5');
  c.rect(14, 20, 1, 1, '#d88'); c.rect(17, 20, 1, 1, '#d88');
  // cheeks
  c.rect(10, 19, 2, 1, '#ffd1dc'); c.rect(20, 19, 2, 1, '#ffd1dc');
  // little hop lines
  c.rect(6, 25, 4, 1, '#ffffff66'); c.rect(22, 25, 4, 1, '#ffffff66');
  c.rect(7, 27, 3, 1, '#ffffff44'); c.rect(22, 27, 3, 1, '#ffffff44');
  return c;
}

function iconDash() {
  // Running figure (dash)
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, '#3a86ff');
  c.rect(2, 2, 28, 3, '#ffffff44');
  // speed lines
  c.rect(3, 12, 6, 2, '#ffffff88'); c.rect(2, 16, 5, 2, '#ffffff66'); c.rect(4, 20, 4, 2, '#ffffff55');
  // head
  c.rect(14, 6, 5, 5, P.outline); c.rect(15, 7, 3, 3, '#ffd9b3');
  // torso (leaning forward)
  c.rect(13, 11, 5, 7, P.outline); c.rect(14, 12, 3, 5, '#ffe066');
  // front arm
  c.rect(18, 11, 4, 2, P.outline); c.rect(19, 11, 2, 2, '#ffd9b3');
  c.rect(21, 13, 2, 2, '#ffd9b3');
  // back arm
  c.rect(10, 13, 3, 2, P.outline); c.rect(11, 13, 2, 2, '#ffd9b3');
  // front leg
  c.rect(16, 17, 3, 3, P.outline); c.rect(17, 17, 2, 3, '#2f3f8f');
  c.rect(18, 20, 4, 2, P.outline); c.rect(19, 20, 3, 2, '#2f3f8f');
  c.rect(22, 21, 2, 2, '#444');
  // back leg
  c.rect(11, 17, 3, 3, P.outline); c.rect(12, 17, 2, 3, '#2f3f8f');
  c.rect(8, 19, 4, 2, P.outline); c.rect(8, 19, 3, 2, '#2f3f8f');
  c.rect(6, 20, 2, 2, '#444');
  // motion dust
  c.rect(24, 23, 2, 2, '#ffffff55'); c.rect(27, 22, 2, 2, '#ffffff44');
  return c;
}

function iconMeleePunch() {
  // Punch / fist (soco)
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, '#ff6b6b');
  c.rect(2, 2, 28, 3, '#ffffff44');
  // impact burst
  c.rect(23, 8, 3, 3, '#fff59d'); c.rect(26, 12, 3, 2, '#fff59d');
  c.rect(24, 14, 2, 2, '#ffffffaa');
  // arm
  c.rect(4, 15, 10, 6, P.outline); c.rect(5, 16, 9, 4, '#ffd9b3');
  c.rect(3, 17, 2, 2, '#f2c9a0');
  // fist
  c.rect(13, 12, 10, 10, P.outline);
  c.rect(14, 13, 8, 8, '#ffd9b3');
  // knuckles/fingers
  c.rect(21, 13, 3, 2, '#f2c9a0'); c.rect(22, 15, 3, 2, '#f2c9a0');
  c.rect(22, 17, 3, 2, '#f2c9a0'); c.rect(21, 19, 3, 2, '#f2c9a0');
  c.rect(16, 14, 2, 1, '#e8b98a'); c.rect(16, 16, 2, 1, '#e8b98a');
  c.rect(16, 18, 2, 1, '#e8b98a');
  // thumb
  c.rect(13, 19, 3, 3, '#ffd9b3'); c.rect(13, 19, 3, 3, P.outline);
  c.rect(14, 20, 1, 1, '#ffd9b3');
  // motion
  c.rect(25, 16, 4, 2, '#ffffff77'); c.rect(26, 19, 3, 1, '#ffffff55');
  return c;
}

function iconMoggingMoai() {
  // Mogging skill icon (pixel-art, based on reference: moai/profile with prominent jaw).
  const c = new Canvas(32, 32);
  const rows = [
    '................................',
    '.##############################.',
    '.#@@@@@@@@@@@@@@@@@@@@@@@@@@@@#.',
    '.#@@@@@@@@@@@@@@@@@@@@@@@@@@@@#.',
    '.#@@@@@@@@@@@@@@@@@@@@@@@@@@@@#.',
    '.########..........############.',
    '.#######..%%%%%%...############.',
    '.######...++++%%==..###########.',
    '.######..+++++%%==..##-########.',
    '.######.+++.++..==..##-########.',
    '.######.++..++......##-#:######.',
    '.######.++..++.......#-#:######.',
    '.######.++..++.......#-#:######.',
    '.######.++.+++%**....#-#:######.',
    '.######..+++++%.=+o...##:######.',
    '.######...++++%%=+++....#######.',
    '.######...++o+%%........#######.',
    '.#######..+%oo%%=...oo...######.',
    '.#######...%%oo%ooooooo..######.',
    '.#######...o%%ooo.....o..######.',
    '.#######...oo%ooooooooo...#####.',
    '.#######....o%%oooo..oo...#####.',
    '.#######..+..o%oooooooo...#####.',
    '.#######..+.O....oooooo...#####.',
    '.#######..+o.......o=ooO..#####.',
    '.########.%ooo.....OOOO...#####.',
    '.########................######.',
    '.###&&&&&&&&&&&&&&&&&&&&&&&&###.',
    '.###$$$$$$$$$$$$$$$$$$$$$$$$###.',
    '.###$$$$$$$$$$$$$$$$$$$$$$$$###.',
    '.##############################.',
    '................................',
  ];
  const pal = {
    '.': [27, 18, 32, 255],
    '#': [47, 63, 143, 255],
    '@': [89, 101, 165, 255],
    '%': [176, 183, 191, 255],
    '+': [194, 200, 207, 255],
    '=': [154, 160, 166, 255],
    '-': [60, 111, 173, 255],
    ':': [56, 99, 165, 255],
    '*': [74, 79, 85, 255],
    'o': [142, 149, 157, 255],
    'O': [0, 0, 0, 255],
    '&': [127, 168, 79, 255],
    '$': [91, 124, 58, 255],
  };
  for (let y = 0; y < 32; y += 1) {
    const row = rows[y];
    for (let x = 0; x < 32; x += 1) {
      const ch = row[x];
      if (pal[ch]) c.set(x, y, pal[ch]);
    }
  }
  return c;
}

function iconShoutScreamProfile() {
  // Profile screaming face with open mouth (facing right)
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, '#5b3a8a');
  c.rect(2, 2, 28, 3, '#ffffff33');

  const skin = '#f2c9a0';
  const shadow = '#d8aa7c';
  const hair = '#4a2f1a';
  // head (profile)
  c.rect(9, 8, 12, 14, P.outline);
  c.rect(10, 9, 10, 12, skin);
  c.rect(10, 9, 7, 12, '#f7d6b2');
  // hair/back of head
  c.rect(8, 8, 4, 13, hair);
  c.rect(9, 7, 8, 3, hair);
  c.rect(17, 8, 2, 3, hair);
  // brow
  c.rect(16, 11, 4, 1, '#6b4a32');
  // eye (wide/screaming)
  c.rect(16, 12, 3, 3, '#ffffff');
  c.rect(17, 13, 1, 1, '#1a1a1a');
  c.rect(16, 12, 3, 3, P.outline);
  // nose bridge/profile
  c.rect(19, 12, 2, 4, shadow);
  c.rect(20, 15, 2, 1, shadow);
  // open mouth (screaming)
  c.rect(18, 17, 6, 5, P.outline);
  c.rect(19, 18, 4, 3, '#3a1020');
  c.rect(19, 20, 4, 1, '#d94a5a'); // tongue
  c.rect(19, 18, 4, 1, '#ffffffaa'); // teeth highlight
  // chin/jaw
  c.rect(14, 20, 4, 2, skin);
  c.rect(12, 19, 2, 2, skin);
  // neck
  c.rect(11, 22, 5, 4, skin);
  c.rect(11, 22, 5, 4, P.outline);
  c.rect(11, 23, 3, 2, shadow);

  // shout waves
  c.rect(24, 12, 2, 2, '#ffffffcc');
  c.rect(27, 11, 2, 3, '#ffffff99');
  c.rect(24, 16, 3, 2, '#ffffffaa');
  c.rect(28, 16, 2, 2, '#ffffff77');
  c.rect(25, 20, 2, 2, '#ffffff88');
  c.rect(28, 21, 2, 2, '#ffffff66');
  return c;
}

function iconFlyWings() {
  // Pair of wings (fly skill)
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, '#4aa7e8');
  c.rect(2, 2, 28, 3, '#ffffff55');
  const wing = '#f3fbff';
  const wing2 = '#d7efff';
  const edge = '#9fd0ff';
  // left wing
  c.rect(4, 13, 4, 3, edge); c.rect(5, 10, 4, 3, edge); c.rect(7, 8, 4, 3, edge);
  c.rect(5, 14, 3, 2, wing); c.rect(6, 11, 4, 3, wing); c.rect(8, 9, 4, 3, wing);
  c.rect(9, 12, 4, 4, wing2); c.rect(11, 14, 3, 4, wing2);
  // right wing
  c.rect(24, 13, 4, 3, edge); c.rect(23, 10, 4, 3, edge); c.rect(21, 8, 4, 3, edge);
  c.rect(24, 14, 3, 2, wing); c.rect(22, 11, 4, 3, wing); c.rect(20, 9, 4, 3, wing);
  c.rect(19, 12, 4, 4, wing2); c.rect(18, 14, 3, 4, wing2);
  // center/body
  c.rect(14, 9, 4, 12, '#ffe08a');
  c.rect(15, 10, 2, 10, '#fff3bf');
  c.rect(14, 8, 4, 2, '#ffd36a');
  c.rect(15, 20, 2, 2, '#e0b85a');
  // sparkles
  c.rect(6, 20, 1, 1, '#ffffffcc'); c.rect(25, 20, 1, 1, '#ffffffcc');
  c.rect(16, 5, 1, 1, '#ffffffcc');
  return c;
}

function iconEnzotellaShot() {
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, '#3a1f14');
  c.rect(2, 2, 28, 2, '#ffffff22');

  // Explosion burst behind the pot.
  for (let y = 2; y < 30; y++) {
    for (let x = 2; x < 30; x++) {
      const dx = x - 15.5;
      const dy = y - 16.0;
      const d = Math.sqrt(dx * dx + dy * dy);
      if (d > 13.5) continue;
      if (d > 11.5) c.set(x, y, '#7a2410');
      else if (d > 9.0) c.set(x, y, '#d45418');
      else if (d > 6.5) c.set(x, y, '#ff8a2a');
      else c.set(x, y, '#ffd36a');
    }
  }
  // Spark rays
  const rays = [[16,1],[16,2],[3,10],[4,10],[28,10],[27,10],[2,18],[3,18],[29,18],[28,18],[6,27],[7,26],[25,27],[24,26],[16,29],[16,28]];
  for (const [rx, ry] of rays) c.set(rx, ry, '#ffd36a');
  const rays2 = [[8,4],[24,4],[4,23],[28,23],[16,0]];
  for (const [rx, ry] of rays2) c.set(rx, ry, '#ffb04a');

  // Enzotella pot on top.
  try {
    const src = readPngRgba(join(ROOT, 'assets/items/enzotella/icon.png'));
    const ox = 6;
    const oy = 6;
    const size = 20;
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const sx = Math.min(src.width - 1, Math.floor(x * src.width / size));
        const sy = Math.min(src.height - 1, Math.floor(y * src.height / size));
        const i = (sy * src.width + sx) * 4;
        const a = src.data[i + 3];
        if (a > 10) c.set(ox + x, oy + y, [src.data[i], src.data[i + 1], src.data[i + 2], a]);
      }
    }
  } catch {
    c.rect(11, 10, 10, 12, '#6b3a1c');
    c.rect(10, 8, 12, 3, '#c7373d');
  }
  return c;
}

function iconKickBoot() {
  // Foot wearing a boot (kicking to the right)
  const c = new Canvas(32, 32);
  c.rect(0, 0, 32, 32, P.outline);
  c.rect(1, 1, 30, 30, '#6b4a2a');
  c.rect(2, 2, 28, 3, '#ffffff33');

  const boot = '#3b2a1a';
  const bootHi = '#5a4030';
  const sole = '#1f1712';
  const pants = '#2f3a66';
  // motion lines
  c.rect(3, 10, 5, 2, '#ffffff66'); c.rect(2, 14, 4, 2, '#ffffff55'); c.rect(4, 18, 3, 2, '#ffffff44');

  // leg/pants (angled kick)
  c.rect(6, 11, 8, 4, P.outline);
  c.rect(7, 12, 6, 2, pants);
  c.rect(12, 13, 6, 4, P.outline);
  c.rect(13, 14, 4, 2, pants);

  // boot
  c.rect(14, 14, 11, 7, P.outline);
  c.rect(15, 15, 9, 5, boot);
  c.rect(15, 15, 7, 2, bootHi);
  // toe/front of boot
  c.rect(22, 16, 5, 5, P.outline);
  c.rect(23, 17, 3, 3, boot);
  c.rect(23, 17, 2, 1, bootHi);
  // sole
  c.rect(15, 20, 12, 2, sole);
  c.rect(24, 20, 3, 1, sole);
  // laces/detail
  c.rect(17, 16, 1, 1, '#d8c8a8'); c.rect(19, 16, 1, 1, '#d8c8a8'); c.rect(18, 17, 1, 1, '#d8c8a8');
  c.rect(20, 17, 1, 1, '#d8c8a8');

  // impact spark
  c.rect(27, 14, 2, 2, '#ffe066'); c.rect(29, 16, 1, 2, '#ffd54d'); c.rect(28, 19, 2, 1, '#fff59d');
  return c;
}

function skillIcon(skillId, hint) {
  if (skillId === 'Jump') return iconJump();
  if (skillId === 'Dash') return iconDash();
  if (skillId === 'Fly') return iconFlyWings();
  if (skillId === 'Melee') return iconMeleePunch();
  if (skillId === 'Mogging') return iconMoggingMoai();
  if (skillId === 'Shout') return iconShoutScreamProfile();
  if (skillId === 'Kick') return iconKickBoot();
  if (skillId === 'EnzotellaShot') return iconEnzotellaShot();
  return icon(...(hint.icon || [P.stoneDark, P.stoneLight]));
}

function projectile(fill) {
  const c = new Canvas(32, 32);
  c.rect(6, 13, 20, 6, P.outline);
  c.rect(7, 14, 18, 4, fill);
  c.rect(22, 12, 6, 8, P.white);
  c.rect(8, 15, 8, 2, '#ffffff66');
  return c;
}

function impact(color) {
  const c = new Canvas(32, 32);
  for (const [x, y, w, h] of [[14,4,4,24],[4,14,24,4],[8,8,4,4],[20,8,4,4],[8,20,4,4],[20,20,4,4]]) c.rect(x,y,w,h,P.outline);
  for (const [x, y, w, h] of [[15,5,2,22],[5,15,22,2],[9,9,2,2],[21,9,2,2],[9,21,2,2],[21,21,2,2]]) c.rect(x,y,w,h,color);
  return c;
}

function dust() {
  const c = new Canvas(32, 32);
  for (const [x, y, col] of [[8,22,P.woodLight],[12,20,P.wood],[16,22,P.woodLight],[20,20,P.wood],[24,22,P.woodLight]]) c.rect(x,y,3,3,col);
  c.rect(10,18,2,2,'#ffffff55'); c.rect(18,18,2,2,'#ffffff55');
  return c;
}

function trail() {
  const c = new Canvas(32, 32);
  for (let i = 0; i < 5; i++) c.rect(4 + i * 5, 14 + (i % 2), 4, 4, i % 2 ? '#ffffffaa' : '#a8d8ff');
  c.rect(24, 13, 4, 6, P.white);
  return c;
}

function aura() {
  const c = new Canvas(32, 32);
  c.rect(10, 8, 12, 16, '#7fd8ff55');
  c.rect(8, 10, 16, 12, '#b8f7ff44');
  c.rect(14, 6, 4, 20, '#ffffff66');
  return c;
}

function splash(color = P.crate) {
  const c = new Canvas(32, 32);
  c.rect(13, 10, 6, 10, color);
  c.rect(8, 14, 16, 4, color);
  c.rect(6, 18, 4, 4, color);
  c.rect(22, 18, 4, 4, color);
  c.rect(14, 8, 4, 3, '#ffffff66');
  return c;
}

function wave() {
  const c = new Canvas(32, 32);
  for (let i = 0; i < 4; i++) c.rect(6 + i * 4, 10 + i, 2, 12 - i * 2, i % 2 ? '#e0b8ff' : '#b088ff');
  c.rect(22, 8, 2, 16, '#ffffff88');
  return c;
}

function particleCanvas(kind, hint) {
  if (kind === 'dust') return dust();
  if (kind === 'trail') return trail();
  if (kind === 'aura') return aura();
  if (kind === 'splash') return splash(typeof hint.entity === 'string' ? hint.entity : P.crate);
  if (kind === 'wave') return wave();
  return impact(hint.impact || P.gold);
}

function assetKindFromPath(path) {
  const name = basename(path, '.png');
  if (name.includes('projectile')) return 'projectile';
  if (name.includes('impact') || name.includes('dust') || name.includes('trail') || name.includes('aura') || name.includes('splash') || name.includes('wave')) return name;
  if (name.includes('icon')) return 'icon';
  return name;
}

export function buildSkillAssets(opts = {}) {
  const force = opts.force ?? false;
  const stats = opts.stats ?? createStats();
  const cache = opts.cache ?? loadCache();
  const contract = loadContract();
  const files = [];
  const outputs = [];
  for (const skill of contract.skills) {
    const declared = skill.assets || {};
    const moduleId = skill.id.replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase();
    const moduleDir = join(ROOT, 'assets/skills', moduleId);
    for (const relPath of Object.values(declared)) {
      if (!relPath) continue;
      files.push(relPath);
      outputs.push(join(ROOT, relPath));
    }
    outputs.push(join(moduleDir, 'manifest.json'));
  }
  const fp = fingerprint([
    { kind: 'file', path: CORE_SKILLS_PATH },
    { kind: 'files', paths: [
      join(ROOT, 'tools/pixel-forge/src/skills.mjs'),
      join(ROOT, 'tools/pixel-forge/src/palette.mjs'),
      join(ROOT, 'tools/pixel-forge/src/png.mjs'),
    ]},
  ]);
  if (scopeCached(cache, 'skills', fp, outputs, force)) {
    stats.skippedScopes += 1;
    if (!opts.cache) saveCache(cache);
    return files;
  }

  for (const skill of contract.skills) {
    const hint = VISUAL_HINTS[skill.id] || { icon: [P.stoneDark, P.stoneLight], particles: 'impact' };
    const declared = skill.assets || {};
    const manifestAssets = {};
    for (const [slot, relPath] of Object.entries(declared)) {
      if (!relPath) continue;
      const abs = join(ROOT, relPath);
      const kind = assetKindFromPath(relPath);
      let canvas = null;
      if (kind === 'icon') canvas = skillIcon(skill.id, hint);
      else if (kind === 'projectile') canvas = projectile(typeof hint.entity === 'string' ? hint.entity : '#8aefff');
      else canvas = particleCanvas(kind === 'impact' ? 'impact' : kind, hint);
      if (canvas) writePngIfChanged(abs, canvas, stats, encodePng);
      manifestAssets[slot] = basename(relPath);
    }
    const moduleId = skill.id.replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase();
    const moduleDir = join(ROOT, 'assets/skills', moduleId);
    mkdirSync(moduleDir, { recursive: true });
    writeJsonIfChanged(join(moduleDir, 'manifest.json'), {
      framework: 'pixel-forge',
      id: moduleId,
      coreId: skill.id,
      contract: 'assets/definitions/generated/skills.json',
      category: skill.category,
      source: skill.source,
      activation: skill.activation,
      assets: manifestAssets,
      declaredPaths: declared,
    }, stats);
  }

  updateScopeCache(cache, 'skills', fp, outputs);
  if (!opts.cache) saveCache(cache);
  return files;
}

export function validateSkillAssets() {
  const contract = loadContract();
  const errors = [];
  for (const skill of contract.skills) {
    const declared = skill.assets || {};
    if (!declared.icon) errors.push(`${skill.id}: missing icon in core contract`);
    for (const [slot, relPath] of Object.entries(declared)) {
      if (!relPath) continue;
      const abs = join(ROOT, relPath);
      if (!existsSync(abs)) errors.push(`${skill.id}: missing declared asset ${slot} -> ${relPath}`);
      else {
        try {
          const b = readFileSync(abs);
          if (b.length < 8 || b[0] !== 137 || b[1] !== 80) errors.push(`${skill.id}: invalid PNG ${relPath}`);
        } catch { errors.push(`${skill.id}: unreadable ${relPath}`); }
      }
    }
  }
  return errors;
}
