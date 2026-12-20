import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { mkdirSync } from 'node:fs';
import { Canvas, encodePng } from './png.mjs';
import { P } from './palette.mjs';
import { writeBufferIfChanged, createStats, fingerprint, loadCache, saveCache, scopeCached, updateScopeCache } from './cache.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../../..');
export const OUT_DIR = join(ROOT, 'assets/tiles');
const S = 32;

const C = {
  grass: P.grass || '#5fbf4a', grassL: P.grassLight || '#8fd46a', grassD: P.grassDark || '#3f8f3a',
  dirt: P.dirt || '#8a5a3a', dirtL: P.dirtLight || '#b07a55', dirtD: P.dirtDark || '#5a3520',
  sand: '#e8d48a', sandL: '#f6e8aa', sandD: '#c8ad62',
  water: '#3f86d8', waterL: '#7ec8ff', waterD: '#2b5fae',
  stone: P.stone || '#7d7f94', stoneL: P.stoneLight || '#a9abbd', stoneD: P.stoneDark || '#56576b',
  wood: P.wood || '#a9744a', woodL: P.woodLight || '#c99563', woodD: P.woodDark || '#744a2a',
  path: '#d9bf78', pathL: '#ecdca0', pathD: '#b8904a',
  street: '#9a9a9a', streetL: '#c6c6c6', streetD: '#666a72',
  white: P.white || '#f8f4e8', black: '#1a1a1a',
  palmTrunk: '#8a5a2e', palmTrunkD: '#5a3418', palmLeaf: '#4dbb5a', palmLeafD: '#2f7a3a',
};

function canvas() { return new Canvas(S, S); }
function fill(c, color){ c.rect(0,0,S,S,color); }
function clear(c){ c.data.fill(0); }

function sheet(canvases, cols){
  const rows = Math.ceil(canvases.length / cols);
  const out = new Canvas(cols * S, rows * S);
  canvases.forEach((cv, i) => {
    const x = (i % cols) * S;
    const y = Math.floor(i / cols) * S;
    out.blit(cv, x, y);
  });
  return out;
}

function grassBase(_mask=15){
  const c=canvas(); fill(c,C.grass);
  for(let y=0;y<S;y++){ for(let x=0;x<S;x++){ const r=(x*7+y*13)%11; if(r===0) c.set(x,y,C.grassL); if(r===1) c.set(x,y,C.grassD); }}
  return c;
}
function sandBase(_mask=15){
  const c=canvas(); fill(c,C.sand);
  for(let y=0;y<S;y++){ for(let x=0;x<S;x++){ const r=(x*5+y*11)%13; if(r===0) c.set(x,y,C.sandL); if(r===1) c.set(x,y,C.sandD); }}
  return c;
}
function dirtBase(){ const c=canvas(); fill(c,C.dirt); for(let y=0;y<S;y++){ for(let x=0;x<S;x++){ const r=(x*7+y*13)%11; if(r===0) c.set(x,y,C.dirtL); if(r===1) c.set(x,y,C.dirtD); }} return c; }
function stoneBase(){ const c=canvas(); fill(c,C.stone); for(let y=0;y<S;y++){ for(let x=0;x<S;x++){ const r=(x*5+y*9)%9; if(r===0) c.set(x,y,C.stoneL); if(r===1) c.set(x,y,C.stoneD); }} return c; }
function mountainBase(){
  const c=canvas(); clear(c);
  // Transparent background; mountain silhouette only.
  for(let y=8;y<30;y++){
    for(let x=2;x<30;x++){
      const dx = Math.abs(x - 15.5);
      const top = 8 + Math.floor(dx * 0.85);
      if (y >= top && y < 30) {
        const shade = (x + y) % 7 === 0 ? '#6a5a4a' : ((x*3+y*5)%11===0 ? '#a89a8a' : '#8a7a6a');
        c.set(x,y,shade);
      }
    }
  }
  // snow cap
  for(let y=8;y<16;y++){
    for(let x=8;x<24;x++){
      const dx = Math.abs(x - 15.5);
      const top = 8 + Math.floor(dx * 0.9);
      const bot = 13 + Math.floor(dx * 0.2);
      if (y >= top && y <= bot) c.set(x,y, (y<11 ? '#f2f2f2' : '#d8d8d8'));
    }
  }
  // small highlight/shadow
  for(let y=14;y<29;y++){ c.set(15-Math.floor((y-8)*0.7), y, '#6f5f52'); }
  return c;
}
function streetBase(){ const c=canvas(); fill(c,C.street); for(let y=0;y<S;y++){ for(let x=0;x<S;x++){ const r=(x*3+y*17)%9; if(r===0) c.set(x,y,C.streetD); if(r===1) c.set(x,y,C.streetL); }} c.rect(0,15,S,2,'#d8d8d8'); c.rect(0,16,S,1,'#f2d45a'); return c; }
function waterFrame(frame, _mask=15){
  const c=canvas(); fill(c,C.water);
  // waves (animated)
  for(let y=0;y<S;y++){
    for(let x=0;x<S;x++){
      const wave=((x+frame*2 + ((y/4)|0)*3)%16);
      if(wave<2) c.set(x,y,C.waterL);
      if(wave===8) c.set(x,y,C.waterD);
    }
  }
  return c;
}

function pathVariant(mask){
  // mask bits: N=1 E=2 S=4 W=8
  const c = canvas(); clear(c);
  const paint = (x0,y0,w,h)=>{
    for(let y=y0;y<y0+h;y++) for(let x=x0;x<x0+w;x++){
      if(x<0||y<0||x>=S||y>=S) continue;
      const r=(x*7+y*5)%10;
      c.set(x,y, r===0?C.pathL : r===1?C.pathD : C.path);
    }
  };
  // center node
  paint(10,10,12,12);
  if(mask&1) paint(10,0,12,12); // N
  if(mask&4) paint(10,20,12,12); // S
  if(mask&2) paint(20,10,12,12); // E
  if(mask&8) paint(0,10,12,12); // W
  if(mask===0) paint(10,10,12,12);
  // border darken
  for(let y=0;y<S;y++) for(let x=0;x<S;x++){
    const i=(y*S+x)*4; if(c.data[i+3]===0) continue;
    const up=y>0?c.data[((y-1)*S+x)*4+3]:0;
    const dn=y<S-1?c.data[((y+1)*S+x)*4+3]:0;
    const lf=x>0?c.data[(y*S+(x-1))*4+3]:0;
    const rt=x<S-1?c.data[(y*S+(x+1))*4+3]:0;
    if((up===0||dn===0||lf===0||rt===0) && ((x+y)%3===0)) c.set(x,y,C.pathD);
  }
  return c;
}

function treeOverlay(){
  const c=canvas(); clear(c);
  const leaf = '#2f8a3a';
  const leafD = '#1f6a2b';
  const leafL = '#4fa64a';
  c.rect(14,18,4,10,C.woodD); c.rect(15,18,2,10,C.wood);
  for(let y=4;y<20;y++) for(let x=6;x<26;x++){ const dx=x-15.5, dy=(y-12); if(dx*dx*0.7 + dy*dy <= 52) c.set(x,y, ((x+y)%5===0)?leafD:leaf); }
  for(let y=6;y<17;y++) for(let x=9;x<23;x++){ const dx=x-15.5, dy=(y-11); if(dx*dx*0.8 + dy*dy <= 28) { if(((x*3+y)%7)===0) c.set(x,y,leafL); } }
  return c;
}
function palmOverlay(){
  const c=canvas(); clear(c);
  // trunk
  c.rect(15,17,3,11,C.palmTrunkD);
  c.rect(16,17,1,11,C.palmTrunk);
  c.set(15,19,C.palmTrunk); c.set(17,22,C.palmTrunk); c.set(15,25,C.palmTrunk);

  // 5-point star leaves
  const cx = 16;
  const cy = 14;
  const angles = [-Math.PI/2, -Math.PI/2 + (2*Math.PI/5), -Math.PI/2 + (4*Math.PI/5), -Math.PI/2 + (6*Math.PI/5), -Math.PI/2 + (8*Math.PI/5)];
  for (let aIndex=0; aIndex<angles.length; aIndex++) {
    const a = angles[aIndex];
    for (let i=1; i<=10; i++) {
      const t = i / 10;
      const r = i;
      const x = Math.round(cx + Math.cos(a) * r);
      const y = Math.round(cy + Math.sin(a) * r * 0.85);
      const col = (i % 2 === 0) ? C.palmLeafD : C.palmLeaf;
      c.set(x,y,col);
      // widen near middle for leaf shape
      if (i > 2 && i < 9) {
        const px = -Math.sin(a);
        const py = Math.cos(a);
        const w = i < 6 ? 1 : 0;
        if (w >= 1) {
          c.set(Math.round(x + px), Math.round(y + py), (i%3===0)?C.palmLeafD:C.palmLeaf);
          c.set(Math.round(x - px), Math.round(y - py), (i%3===1)?C.palmLeafD:C.palmLeaf);
        }
      }
      // droop tip
      if (i > 7) {
        const droop = Math.round((i-7) * 0.6);
        c.set(x, y + droop, (i%2===0)?C.palmLeafD:C.palmLeaf);
      }
    }
  }
  // crown
  c.rect(15,13,3,3,C.palmLeafD);
  c.set(16,13,C.palmLeaf);
  // coconuts
  c.set(14,16,'#7a4a22');
  c.set(15,17,'#8a5a2e');
  c.set(17,16,'#6a3e1a');
  return c;
}
function rocksOverlay(){
  const c=canvas(); clear(c);
  const dots=[[6,8],[22,10],[10,22],[25,24],[16,16],[5,27],[20,5]];
  for(const [x,y] of dots){ c.rect(x,y,2,2,C.stoneD); c.set(x,y,C.stoneL); }
  return c;
}
function houseOverlay(){
  const c=canvas(); clear(c);
  // roof (pointing up)
  for(let row=0;row<8;row++){ const w=2+row*3; const x=Math.floor((S-w)/2); c.rect(x,4+row,w,1,'#d85a4a'); }
  for(let row=0;row<7;row++){ const w=2+row*3; const x=Math.floor((S-w)/2); c.rect(x,5+row,w,1,'#c84a3e'); }
  // walls
  c.rect(6,12,20,16,C.woodL); c.rect(6,12,20,1,C.woodD); c.rect(6,27,20,1,C.woodD);
  c.rect(6,12,1,16,C.woodD); c.rect(25,12,1,16,C.woodD);
  // door
  c.rect(14,20,4,8,C.woodD); c.rect(15,21,2,6,'#6b3e1e'); c.set(16,24,'#f2d45a');
  // windows
  c.rect(8,16,4,4,C.waterL); c.rect(20,16,4,4,C.waterL);
  c.rect(9,16,1,4,'#b8e8ff'); c.rect(21,16,1,4,'#b8e8ff');
  c.rect(8,17,4,1,'#b8e8ff'); c.rect(20,17,4,1,'#b8e8ff');
  return c;
}
function stageMarker(kind){
  const c=canvas(); clear(c);
  const drawOne = (ox, oy, w, h, color, light) => {
    c.rect(ox,oy,w,h,color);
    c.rect(ox+2,oy+2,w-4,h-4,light);
    c.rect(ox+Math.floor(w/2)-2, oy+Math.floor(h/2)-2, 4,4,C.white);
    for(let i=ox;i<ox+w;i++){ c.set(i,oy,C.black); c.set(i,oy+h-1,C.black); }
    for(let i=oy;i<oy+h;i++){ c.set(ox,i,C.black); c.set(ox+w-1,i,C.black); }
  };
  if(kind === 'sheet' || kind === 'both'){
    drawOne(4,4,24,24,'#f2c84a','#ffe07a');      // open/uncleared (variant 0)
    // cleared as second frame in a 2-col sheet? we'll handle via build; but keep single fallback
  } else if(kind==='cleared'){
    drawOne(4,4,24,24,'#4fbf5a','#9be89b');
  } else {
    drawOne(4,4,24,24,'#f2c84a','#ffe07a');
  }
  return c;
}

function stageSheet(){
  const open = stageMarker('open');
  const cleared = stageMarker('cleared');
  return sheet([open, cleared], 2);
}

function edgeOverlay(mask, innerColor, outerColor){
  // mask bits: N=1 E=2 S=4 W=8 indicate neighbor of OTHER type in that direction.
  // Draw a soft border on the sides where neighbor differs.
  const c = canvas(); clear(c);
  const paintBand = (x0,y0,w,h,alphaColor,alphaColor2) => {
    for(let y=y0;y<y0+h;y++) for(let x=x0;x<x0+w;x++){
      if(x<0||y<0||x>=S||y>=S) continue;
      if(((x+y)%2)===0) c.set(x,y,alphaColor); else c.set(x,y,alphaColor2);
    }
  };
  if(mask&1){ paintBand(0,0,S,4,outerColor,innerColor); paintBand(0,4,S,2,innerColor,innerColor); }
  if(mask&4){ paintBand(0,S-4,S,4,outerColor,innerColor); paintBand(0,S-6,S,2,innerColor,innerColor); }
  if(mask&2){ paintBand(S-4,0,4,S,outerColor,innerColor); paintBand(S-6,0,2,S,innerColor,innerColor); }
  if(mask&8){ paintBand(0,0,4,S,outerColor,innerColor); paintBand(4,0,2,S,innerColor,innerColor); }
  // corners (rounding)
  if((mask&1)&&(mask&2)) { paintBand(S-6,0,6,6,outerColor,innerColor); }
  if((mask&1)&&(mask&8)) { paintBand(0,0,6,6,outerColor,innerColor); }
  if((mask&4)&&(mask&2)) { paintBand(S-6,S-6,6,6,outerColor,innerColor); }
  if((mask&4)&&(mask&8)) { paintBand(0,S-6,6,6,outerColor,innerColor); }
  return c;
}

export function buildOverworld(opts = {}){
  const stats = createStats();
  const cache = opts.noCache ? { version: 1, scopes: {} } : loadCache();
  const ctx = { stats, cache, noCache: !!opts.noCache, force: !!opts.force };
  const scope = 'overworld-v2';
  const blocks = [
    { id:'empty', sheet: canvas(), cols:1, rows:1, variants:'single' },
    { id:'grass', sheet: sheet(Array.from({length:16},(_,m)=>grassBase(m)), 4), cols:4, rows:4, variants:'mask4' },
    { id:'sand', sheet: sheet(Array.from({length:16},(_,m)=>sandBase(m)), 4), cols:4, rows:4, variants:'mask4' },
    { id:'street', sheet: streetBase(), cols:1, rows:1, variants:'single' },
    { id:'dirt', sheet: dirtBase(), cols:1, rows:1, variants:'single' },
    { id:'stone', sheet: stoneBase(), cols:1, rows:1, variants:'single' },
    { id:'mountain', sheet: mountainBase(), cols:1, rows:1, variants:'single' },
    { id:'water', sheet: (()=>{ const frames=[]; for(let m=0;m<16;m++) for(let f=0;f<4;f++) frames.push(waterFrame(f,m)); return sheet(frames,4); })(), cols:4, rows:16, variants:'mask4x4frames' },
    { id:'path', sheet: sheet(Array.from({length:16},(_,m)=>pathVariant(m)), 4), cols:4, rows:4, variants:'mask4' },
    { id:'tree', sheet: treeOverlay(), cols:1, rows:1, variants:'single' },
    { id:'palm', sheet: palmOverlay(), cols:1, rows:1, variants:'single' },
    { id:'rock', sheet: rocksOverlay(), cols:1, rows:1, variants:'single' },
    { id:'house', sheet: houseOverlay(), cols:1, rows:1, variants:'single' },
    { id:'stage', sheet: stageSheet(), cols:2, rows:1, variants:'open_cleared' },
  ];
  const outputs = blocks.flatMap((b) => [join(OUT_DIR, b.id, 'sheet.png'), join(OUT_DIR, b.id, 'manifest.json')]);
  const payload = { names: blocks.map((b)=>b.id), size: S, layout:'sheets' };
  if (!ctx.noCache && scopeCached(cache, scope, fingerprint(payload), outputs, ctx.force)) {
    stats.skippedScopes++; console.log('overworld: skip (cache hit)'); return stats;
  }
  mkdirSync(OUT_DIR, { recursive: true });

  for (const b of blocks){
    const dir = join(OUT_DIR, b.id);
    mkdirSync(dir, { recursive: true });
    writeBufferIfChanged(join(dir, 'sheet.png'), encodePng(b.sheet), ctx, { trackDir: false });
    const manifest = { id: b.id, tileSize: S, cols: b.cols, rows: b.rows, variants: b.variants };
    writeBufferIfChanged(join(dir, 'manifest.json'), Buffer.from(JSON.stringify(manifest, null, 2) + '\n'), ctx, { trackDir: false });
  }

  updateScopeCache(cache, scope, fingerprint(payload), outputs);
  saveCache(cache);
  console.log(`overworld tiles: ${blocks.length}`);
  return stats;
}
