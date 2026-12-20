export function parseOverworldText(source) {
  const lines = String(source).replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n');
  const meta = { name: '', world: '', background: 'ocean', music: 'overworld_theme' };
  const legend = []; // { symbol, def: { base, layer, top, group, spawn, id, level, name } , raw }
  const pathGroups = []; // { name, props: {locked, unlock_on_cleared, ...} }
  let section = 'meta';
  let grid = [];

  for (const raw of lines) {
    const line = raw.replace(/\n$/, '');
    const t = line.trim();
    const low = t.toLowerCase();
    if (low === '[metadata]') { section = 'metadata'; continue; }
    if (low === '[legend]' || low === '[defs]') { section = 'legend'; continue; }
    if (low === '[path_groups]' || low === '[groups]') { section = 'path_groups'; continue; }
    if (low === '[map]' || low === '[grid]') { section = 'map'; continue; }
    if (!t) {
      if (section === 'map') { /* ignore trailing blanks */ }
      continue;
    }
    if (section !== 'map' && t.startsWith('#')) continue;

    if (section === 'meta' || section === 'metadata') {
      if (t.includes('=')) {
        // could be malformed, ignore
      }
      if (t.includes(':') && !t.includes('=')) {
        const [k, ...rest] = t.split(':');
        const key = k.trim().toLowerCase();
        const val = rest.join(':').trim();
        if (key === 'name') meta.name = val;
        else if (key === 'world') meta.world = val;
        else if (key === 'background' || key === 'bg') meta.background = val;
        else if (key === 'music') meta.music = val;
      } else if (section === 'meta' && looksLikeGridLine(t)) {
        section = 'map'; grid.push(line);
      }
    } else if (section === 'legend') {
      if (!t.includes('=')) { if (looksLikeGridLine(t)) { section = 'map'; grid.push(line); } continue; }
      const [symRaw, ...rest] = t.split('=');
      const symbol = (symRaw.trim()[0] ?? '.');
      const def = parseDef(rest.join('=').trim());
      legend.push({ symbol, def });
    } else if (section === 'path_groups') {
      if (!t.includes(':')) continue;
      const [nameRaw, ...rest] = t.split(':');
      const name = nameRaw.trim();
      const props = parseDef(rest.join(':').trim());
      pathGroups.push({ name, props });
    } else if (section === 'map') {
      grid.push(line);
    }
  }

  while (grid.length && grid[grid.length - 1].trim() === '') grid.pop();
  const width = Math.max(1, ...grid.map((l) => [...l].length));
  grid = grid.map((l) => {
    const chars = [...l];
    while (chars.length < width) chars.push('.');
    return chars.join('');
  });
  return { meta, legend, pathGroups, grid, width, height: grid.length };
}

function looksLikeGridLine(t) {
  return t.length > 0 && !t.includes('=') && !t.includes(':') && !t.startsWith('[');
}

export function parseDef(text) {
  const out = {};
  const tokens = String(text).trim().split(/\s+/).filter(Boolean);
  for (const part of tokens) {
    let k;
    let v;
    if (part.includes('=')) {
      const idx = part.indexOf('=');
      k = part.slice(0, idx).trim();
      v = part.slice(idx + 1).trim();
    } else if (part.includes(':')) {
      const idx = part.indexOf(':');
      k = part.slice(0, idx).trim();
      v = part.slice(idx + 1).trim();
    } else {
      // Bare token like a tile name in stack form ("grass path stage") is not representable
      // as key/value; ignore here (structured defs use key:value/key=value).
      continue;
    }
    if (!k) continue;
    out[k] = v;
  }
  return out;
}

export function serializeDef(def) {
  const order = ['base', 'layer', 'top', 'group', 'spawn', 'id', 'level', 'name', 'locked', 'unlock_on_cleared'];
  const parts = [];
  const emit = (k, v) => {
    if (v === undefined || v === '' || v === null) return;
    // Keep overworld tile props in the project's existing style.
    if (['base', 'layer', 'overlay', 'top'].includes(k)) parts.push(`${k}:${v}`);
    else parts.push(`${k}=${v}`);
  };
  for (const k of order) emit(k, def[k]);
  for (const [k, v] of Object.entries(def || {})) {
    if (order.includes(k)) continue;
    emit(k, v);
  }
  return parts.join(' ');
}

export function serializeOverworldText({ meta, legend, pathGroups, grid }) {
  const out = [];
  out.push('# Overworld map (single layer; tile defs decide base/overlay)');
  out.push('');
  out.push('[metadata]');
  out.push(`name: ${meta.name || 'World 1'}`);
  out.push(`world: ${meta.world || '1'}`);
  out.push(`background: ${meta.background || 'ocean'}`);
  out.push(`music: ${meta.music || 'overworld_theme'}`);
  out.push('');
  out.push('[legend]');
  for (const entry of legend) {
    out.push(`${entry.symbol} = ${serializeDef(entry.def || {})}`);
  }
  out.push('');
  out.push('[path_groups]');
  for (const g of pathGroups) {
    out.push(`${g.name}: ${serializeDef(g.props || {})}`);
  }
  out.push('');
  out.push('[map]');
  for (const row of grid) out.push(row);
  out.push('');
  return out.join('\n');
}

export function setOverworldTile(source, row, col, ch) {
  const parsed = parseOverworldText(source);
  if (row < 0 || row >= parsed.grid.length) throw new Error(`Row out of range: ${row}`);
  const chars = [...parsed.grid[row]];
  if (col < 0 || col >= chars.length) throw new Error(`Col out of range: ${col}`);
  chars[col] = ch;
  parsed.grid[row] = chars.join('');
  // preserve original metadata/legend/groups by roundtripping through parsed
  return serializeOverworldText(parsed);
}

export function parseOverworldGrid(source) {
  return parseOverworldText(source).grid;
}

export function ensureOverworldStageDef(overworld, { symbol, id, level, name, base = 'grass', path = 'path' }) {
  const exists = overworld.legend.some((e) => e.def?.id === id || e.def?.level === level);
  if (exists) return overworld;
  return {
    ...overworld,
    legend: [...overworld.legend, { symbol, def: { base, layer: path, top: 'stage', id, level, name } }],
  };
}
