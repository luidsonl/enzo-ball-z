import { ALL_ENTRIES } from './palette.mjs';

function parseLangTextPairs(input) {
  const texts = {};
  const s = String(input || '').trim();
  if (!s) return texts;
  if (s.includes('|')) {
    for (const part of s.split('|')) {
      const p = part.trim();
      const eq = p.indexOf('=');
      if (eq <= 0) continue;
      const lang = p.slice(0, eq).trim().toLowerCase();
      let text = p.slice(eq + 1).trim();
      if (text.startsWith('"') && text.endsWith('"') && text.length >= 2) text = text.slice(1, -1);
      if (lang && text) texts[lang] = text;
    }
    return texts;
  }
  let rest = s;
  while (rest) {
    const eq = rest.indexOf('=');
    if (eq <= 0) break;
    const lang = rest.slice(0, eq).trim().toLowerCase();
    let after = rest.slice(eq + 1).trimStart();
    let value = '';
    if (after.startsWith('"')) {
      after = after.slice(1);
      let out = '';
      let esc = false;
      let i = 0;
      for (; i < after.length; i++) {
        const ch = after[i];
        if (esc) { out += ch; esc = false; continue; }
        if (ch === '\\') { esc = true; continue; }
        if (ch === '"') { i++; break; }
        out += ch;
      }
      value = out;
      rest = after.slice(i).trimStart();
    } else {
      const m = after.match(/^(\S+)(?:\s+|$)/);
      value = m ? m[1] : after;
      rest = after.slice(value.length).trimStart();
    }
    if (lang && value) texts[lang] = value;
    else break;
  }
  return texts;
}

function serializeLangTextPairs(texts) {
  const entries = Object.entries(texts || {}).filter(([, v]) => String(v || '').trim());
  if (!entries.length) return '';
  return entries.map(([k, v]) => `${k}="${String(v).replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`).join(' ');
}

export function parseLevelText(source) {
  const lines = source.replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n');
  const meta = { name: '', world: '', background: 'hills_day', music: 'stage_theme', stage: 1 };
  const legend = []; // {symbol, value, texts?}
  const signs = [];
  let section = 'meta';
  let grid = [];

  for (const raw of lines) {
    const line = raw.replace(/\n$/, '');
    const t = line.trim();
    const low = t.toLowerCase();
    if (low === '[legend]') { section = 'legend'; continue; }
    if (low === '[signs]') { section = 'signs'; continue; }
    if (low === '[map]' || low === '[grid]') { section = 'map'; continue; }
    if (section !== 'map' && (!t || t.startsWith('#'))) continue;

    if (section === 'meta') {
      if (t.includes(':')) {
        const [kRaw, ...rest] = t.split(':');
        const k = kRaw.trim().toLowerCase();
        const v = rest.join(':').trim();
        if (k === 'name') meta.name = v;
        else if (k === 'world') meta.world = v;
        else if (k === 'background' || k === 'bg') meta.background = v;
        else if (k === 'music' || k === 'bgm' || k === 'song') meta.music = v;
        else if (k === 'stage' || k === 'level') meta.stage = parseInt(v, 10) || 1;
      } else {
        section = 'map';
        grid.push(line);
      }
    } else if (section === 'legend') {
      if (t.includes('=')) {
        // Symbol is the first char; delimiter is the next '=' after it.
        // Handles both `B = block:block` and `= = block:platform`.
        const symbol = (t.trim()[0] ?? '.');
        const afterSymbol = t.trim().slice(1);
        const eq = afterSymbol.indexOf('=');
        if (eq < 0) { section = 'map'; grid.push(line); continue; }
        const right = afterSymbol.slice(eq + 1).trim();
        let value = right;
        let texts = {};
        if (right.includes('|')) {
          const [target, ...metaParts] = right.split('|');
          value = target.trim();
          texts = parseLangTextPairs(metaParts.join('|'));
        } else {
          // value may include inline en="..." pt="..." metadata
          const m = right.match(/\s+(en=|pt=)/);
          if (m && m.index !== undefined) {
            value = right.slice(0, m.index).trim();
            texts = parseLangTextPairs(right.slice(m.index).trim());
          } else {
            value = right.trim();
          }
        }
        const entry = { symbol, value };
        if (Object.keys(texts).length) entry.texts = texts;
        legend.push(entry);
      } else {
        section = 'map';
        grid.push(line);
      }
    } else if (section === 'signs') {
      signs.push(t);
    } else if (section === 'map') {
      grid.push(line);
    }
  }

  if (!grid.length && !source.includes('[map]') && !source.includes('[legend]')) {
    grid = source.replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n').filter((l) => l.length > 0);
  }
  while (grid.length && grid[grid.length - 1].trim() === '') grid.pop();
  const width = Math.max(1, ...grid.map((l) => [...l].length));
  grid = grid.map((l) => {
    const chars = [...l];
    while (chars.length < width) chars.push('.');
    return chars.join('');
  });
  return { meta, legend, signs, grid, width, height: grid.length };
}

export function serializeLevel({ meta, legend, signs = [], grid }) {
  const out = [];
  out.push(`name: ${meta.name || 'New Level'}`);
  out.push(`world: ${meta.world || 'custom'}`);
  out.push(`background: ${meta.background || 'hills_day'}`);
  out.push(`music: ${meta.music || 'stage_theme'}`);
  out.push(`stage: ${meta.stage || 1}`);
  out.push('');
  out.push('[legend]');
  for (const entry of legend) {
    const extra = serializeLangTextPairs(entry.texts);
    out.push(`${entry.symbol} = ${entry.value}${extra ? ' ' + extra : ''}`);
  }
  if (signs.length) {
    out.push('');
    out.push('[signs]');
    for (const s of signs) out.push(s);
  }
  out.push('');
  out.push('[map]');
  for (const row of grid) out.push(row);
  out.push('');
  return out.join('\n');
}

export function normalizeLegend(level) {
  const used = new Set();
  for (const row of level.grid) for (const ch of [...row]) used.add(ch);

  const bySymbol = new Map();
  for (const e of level.legend) if (e.symbol && e.value) bySymbol.set(e.symbol, { ...e });

  // Auto-add missing used symbols with best guess from defaults.
  for (const sym of used) {
    if (bySymbol.has(sym)) continue;
    const entry = ALL_ENTRIES.find((x) => x.defaultSymbol === sym);
    if (entry) bySymbol.set(sym, { symbol: sym, value: entry.legendValue });
    else bySymbol.set(sym, { symbol: sym, value: sym === '.' ? 'block:empty' : `unknown:${sym}` });
  }

  // Keep legend entries that are used OR are explicitly declared (so user can predeclare before placing).
  // But avoid duplicates and keep order: existing first, then appended.
  const legend = [];
  const seen = new Set();
  for (const e of (level.legend || [])) {
    if (!e?.symbol || !e?.value || seen.has(e.symbol)) continue;
    seen.add(e.symbol);
    legend.push(bySymbol.get(e.symbol) || e);
  }
  for (const [symbol, entry] of bySymbol.entries()) {
    if (seen.has(symbol)) continue;
    // include undeclared-but-used symbols (auto) and keep them
    if (!used.has(symbol)) continue;
    seen.add(symbol);
    legend.push(entry);
  }

  legend.sort((a, b) => {
    const ia = ALL_ENTRIES.findIndex((e) => e.legendValue === a.value);
    const ib = ALL_ENTRIES.findIndex((e) => e.legendValue === b.value);
    const ra = ia === -1 ? 999 : ia;
    const rb = ib === -1 ? 999 : ib;
    if (ra !== rb) return ra - rb;
    return a.symbol.localeCompare(b.symbol);
  });
  return { ...level, legend, width: Math.max(1, ...(level.grid.map((l) => [...l].length))), height: level.grid.length };
}

export function ensureLegendEntry(level, { symbol, value, texts }) {
  const legend = [...(level.legend || [])];
  const idx = legend.findIndex((e) => e.symbol === symbol);
  const entry = { symbol, value, ...(texts && Object.keys(texts).length ? { texts } : {}) };
  if (idx >= 0) legend[idx] = { ...legend[idx], ...entry };
  else legend.push(entry);
  return { ...level, legend };
}

export function createEmptyLevel({ id, name, world = 'green_hills', background = 'hills_day', music = 'stage_theme', stage = 1, width = 60, height = 18, groundRows = 2 }) {
  const grid = [];
  for (let y = 0; y < height; y++) {
    let row = '';
    for (let x = 0; x < width; x++) {
      const isGround = y >= height - groundRows;
      row += isGround ? '#' : '.';
    }
    grid.push(row);
  }
  const py = Math.max(0, height - groundRows - 1);
  grid[py] = replaceAt(grid[py], 2, 'P');
  grid[py] = replaceAt(grid[py], Math.max(3, width - 4), 'F');
  const level = {
    meta: { name: name || id, world, background, music, stage },
    legend: [],
    signs: [],
    grid,
    width,
    height,
  };
  return normalizeLegend(level);
}

function replaceAt(s, index, ch) {
  if (index < 0 || index >= s.length) return s;
  return s.slice(0, index) + ch + s.slice(index + 1);
}
