import './style.css';
import { parseLevelText, serializeLevel, normalizeLegend, ensureLegendEntry } from '../src/level_format.mjs';
import { parseOverworldText, serializeOverworldText, parseOverworldGrid } from '../src/overworld_format.mjs';
import { BLOCKS, ENEMIES, ITEMS, MARKERS, ALL_ENTRIES } from '../src/palette.mjs';
import { renderAssetTypePicker, bindAssetTypePicker } from './AssetTypePicker.js';

const state = {
  mode: 'levels',
  levels: [],
  currentLevelId: null,
  level: null,      // {meta,legend,signs,grid,width,height}
  overworld: null,  // {meta,legend,pathGroups,grid,width,height,source}
  palette: null,
  selected: { symbol: '#', label: 'ground', kind: 'stage' },
  painting: false,
  erase: false,
  expandedDefs: new Set(),
  tool: 'paint', // paint | pick | select
  zoom: 1,
  hover: null, // {x,y}
  selection: null, // {x,y,w,h}
  selectionStart: null,
  clipboard: null, // {w,h,rows}
  history: [],
  future: [],
  historyLimit: 100,
  typePicker: { openRow: null, search: '' },
};

const $ = (id) => document.getElementById(id);
const statusEl = $('status');
const setStatus = (msg, kind = '') => { statusEl.textContent = msg; statusEl.className = `status ${kind}`; };

async function api(path, opts = {}) {
  const res = await fetch(path, { headers: { 'Content-Type': 'application/json', ...(opts.headers || {}) }, ...opts });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
  return data;
}

function esc(s) { return String(s).replace(/[&<>"']/g, (c) => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[c])); }

function currentGrid() { return state.mode === 'levels' ? (state.level?.grid || []) : (state.overworld?.grid || []); }
function setCurrentGrid(grid) {
  if (state.mode === 'levels' && state.level) { state.level.grid = grid; state.level.height = grid.length; state.level.width = Math.max(1, ...grid.map(l=>[...l].length)); }
  if (state.mode === 'overworld' && state.overworld) { state.overworld.grid = grid; state.overworld.height = grid.length; state.overworld.width = Math.max(1, ...grid.map(l=>[...l].length)); }
}

function renderLevelList() {
  const root = $('levels-list');
  root.innerHTML = '';
  for (const id of state.levels) {
    const btn = document.createElement('button');
    btn.className = `list-item ${state.currentLevelId === id ? 'active' : ''}`;
    btn.textContent = id;
    btn.onclick = () => loadLevel(id);
    root.appendChild(btn);
  }
}

function setEditorTitle() {
  if (state.mode === 'levels') {
    $('editor-title').textContent = state.currentLevelId ? `Level: ${state.currentLevelId}` : 'No level loaded';
    $('editor-sub').textContent = state.currentLevelId ? `assets/levels/${state.currentLevelId}.txt` : '';
  } else {
    $('editor-title').textContent = 'Overworld';
    $('editor-sub').textContent = 'assets/overworld/world1.txt';
  }
}

function renderMeta() {
  const isLevel = state.mode === 'levels';
  $('level-meta').classList.toggle('hidden', !isLevel);
  $('world-meta').classList.toggle('hidden', isLevel);
  $('create-level-panel').classList.toggle('hidden', !isLevel);
  $('path-groups-panel').classList.toggle('hidden', isLevel);
  $('normalize-btn').textContent = isLevel ? 'Normalize' : 'Refresh source';
  if (isLevel && state.level) {
    $('meta-name').value = state.level.meta.name || '';
    $('meta-world').value = state.level.meta.world || '';
    $('meta-background').value = state.level.meta.background || '';
    $('meta-music').value = state.level.meta.music || '';
    $('meta-stage').value = String(state.level.meta.stage || 1);
  }
  if (!isLevel && state.overworld) {
    $('ow-meta-name').value = state.overworld.meta?.name || '';
    $('ow-meta-world').value = state.overworld.meta?.world || '';
    $('ow-meta-background').value = state.overworld.meta?.background || '';
    $('ow-meta-music').value = state.overworld.meta?.music || '';
  }
}

function readMetaIntoState() {
  if (state.mode === 'levels' && state.level) {
    state.level.meta.name = $('meta-name').value;
    state.level.meta.world = $('meta-world').value;
    state.level.meta.background = $('meta-background').value;
    state.level.meta.music = $('meta-music').value;
    state.level.meta.stage = parseInt($('meta-stage').value || '1', 10) || 1;
  }
  if (state.mode === 'overworld' && state.overworld) {
    state.overworld.meta = state.overworld.meta || {};
    state.overworld.meta.name = $('ow-meta-name').value;
    state.overworld.meta.world = $('ow-meta-world').value;
    state.overworld.meta.background = $('ow-meta-background').value;
    state.overworld.meta.music = $('ow-meta-music').value;
  }
}

function levelDefRows() { return (state.level?.legend || []); }
function overworldDefRows() { return (state.overworld?.legend || []); }

function renderDefEditor() {
  const root = $('def-editor');
  if (state.mode === 'levels') {
    if (!state.level) { root.innerHTML = '<div class="muted small">Load or create a level.</div>'; return; }
    const rows = levelDefRows();
    root.innerHTML = `
      <div class="def-table">
        <div class="def-head stage"><span>Sym</span><span>Type / ID</span><span>Attributes</span><span></span></div>
        ${rows.map((e, i) => {
          const expanded = state.expandedDefs.has(`lvl:${e.symbol}:${i}`);
          const isSign = (e.value || '') === 'block:sign';
          const hasAttrs = isSign || (e.texts && Object.keys(e.texts).length);
          return `
          <div class="def-row stage">
            <input data-i="${i}" data-k="symbol" value="${esc(e.symbol || '')}" maxlength="1" />
            ${renderAssetTypePicker({ rowIndex: i, value: e.value || '', options: ALL_ENTRIES, search: state.typePicker?.search || '', open: state.typePicker?.openRow === i })}
            <button class="btn small" data-toggle-def="${i}">${expanded ? 'Hide attributes' : 'Edit attributes'}${hasAttrs ? ' •' : ''}</button>
            <button class="btn small danger" data-del="${i}">✕</button>
          </div>
          ${expanded ? `
          <div class="def-details">
            <div class="def-details-title">Definition attributes${isSign ? ' (Sign translations)' : ''}</div>
            <label>EN <input data-i="${i}" data-k="en" value="${esc(e.texts?.en || '')}" placeholder="English text" /></label>
            <label>PT <input data-i="${i}" data-k="pt" value="${esc(e.texts?.pt || '')}" placeholder="Texto em português" /></label>
            ${!isSign ? '<div class="muted small">Translation fields are used by sign definitions (<code>block:sign</code>).</div>' : ''}
          </div>` : ''}`;
        }).join('')}
      </div>`;
    root.querySelectorAll('[data-k]').forEach(el => {
      el.addEventListener('change', () => {
        const i = Number(el.dataset.i); const k = el.dataset.k; const row = state.level.legend[i]; if (!row) return;
        pushHistory();
        if (k === 'symbol') row.symbol = (el.value || '.').slice(0,1);
        else if (k === 'value') row.value = el.value;
        else if (k === 'en' || k === 'pt') { row.texts = { ...(row.texts||{}) }; row.texts[k] = el.value; if (!row.texts[k]) delete row.texts[k]; if (!Object.keys(row.texts).length) delete row.texts; }
        syncSelectedToDefs();
        renderPalette(); renderTracking(); updateSourceView();
        if (k === 'value') renderDefEditor();
      });
    });
    root.querySelectorAll('[data-del]').forEach(btn => btn.addEventListener('click', () => {
      pushHistory();
      const i = Number(btn.dataset.del); state.level.legend.splice(i,1); syncSelectedToDefs(); renderDefEditor(); renderPalette(); renderTracking(); updateSourceView();
    }));
    root.querySelectorAll('[data-toggle-def]').forEach(btn => btn.addEventListener('click', () => {
      const i = Number(btn.dataset.toggleDef); const key = `lvl:${state.level.legend[i]?.symbol ?? ''}:${i}`;
      if (state.expandedDefs.has(key)) state.expandedDefs.delete(key); else state.expandedDefs.add(key);
      renderDefEditor();
    }));
    rows.forEach((_, i) => {
      bindAssetTypePicker(root, {
        rowIndex: i,
        onToggle: () => {
          const open = state.typePicker?.openRow === i;
          state.typePicker = { openRow: open ? null : i, search: '' };
          renderDefEditor();
        },
        onSearch: (q) => {
          state.typePicker = { openRow: i, search: q };
          renderDefEditor();
        },
        onPick: (value) => {
          const row = state.level.legend[i]; if (!row) return;
          pushHistory();
          row.value = value;
          state.typePicker = { openRow: null, search: '' };
          syncSelectedToDefs();
          renderDefEditor(); renderPalette(); renderTracking(); updateSourceView();
        },
      });
    });
  } else {
    if (!state.overworld) { root.innerHTML = '<div class="muted small">Load overworld.</div>'; return; }
    const rows = overworldDefRows();
    root.innerHTML = `
      <div class="def-table world">
        <div class="def-head"><span>Sym</span><span>Base</span><span>Layer</span><span>Top</span><span>Group</span><span>Spawn</span><span>Stage ID</span><span>Level</span><span>Name</span><span></span></div>
        ${rows.map((e, i) => {
          const d = e.def || {};
          return `<div class="def-row">
            <input data-i="${i}" data-k="symbol" value="${esc(e.symbol||'')}" maxlength="1" />
            <input data-i="${i}" data-k="base" value="${esc(d.base||'')}" placeholder="grass" />
            <input data-i="${i}" data-k="layer" value="${esc(d.layer||'')}" placeholder="path" />
            <input data-i="${i}" data-k="top" value="${esc(d.top||'')}" placeholder="stage/house" />
            <input data-i="${i}" data-k="group" value="${esc(d.group||'')}" placeholder="after_1x1" />
            <select data-i="${i}" data-k="spawn"><option value="" ${!d.spawn?'selected':''}>no</option><option value="true" ${d.spawn==='true'?'selected':''}>true</option></select>
            <input data-i="${i}" data-k="id" value="${esc(d.id||'')}" placeholder="1x1" />
            <input data-i="${i}" data-k="level" value="${esc(d.level||'')}" placeholder="assets/levels/1x1.txt" />
            <input data-i="${i}" data-k="name" value="${esc(d.name||'')}" placeholder="1" />
            <button class="btn small danger" data-del="${i}">✕</button>
          </div>`;
        }).join('')}
      </div>`;
    root.querySelectorAll('[data-k]').forEach(el => {
      el.addEventListener('change', () => {
        const i = Number(el.dataset.i); const k = el.dataset.k; const row = state.overworld.legend[i]; if (!row) return;
        pushHistory();
        if (k === 'symbol') row.symbol = (el.value || '.').slice(0,1);
        else { row.def = { ...(row.def||{}) }; if (el.value === '') delete row.def[k]; else row.def[k] = el.value; }
        syncSelectedToDefs(); renderPalette(); renderTracking(); updateSourceView();
      });
    });
    root.querySelectorAll('[data-del]').forEach(btn => btn.addEventListener('click', () => {
      pushHistory();
      const i = Number(btn.dataset.del); state.overworld.legend.splice(i,1); syncSelectedToDefs(); renderDefEditor(); renderPalette(); renderTracking(); updateSourceView();
    }));
  }
}

function syncSelectedToDefs() {
  const defs = state.mode === 'levels' ? levelDefRows() : overworldDefRows();
  if (!defs.length) return;
  if (!defs.some(d => d.symbol === state.selected.symbol)) {
    const d = defs[0];
    state.selected = { symbol: d.symbol, label: defLabel(d), kind: state.mode };
  }
}

function defLabel(d) {
  if (state.mode === 'levels') return d.value || d.symbol;
  const p = d.def || {};
  return [p.top, p.layer, p.base, p.id].filter(Boolean).join(':') || 'tile';
}

function renderPalette() {
  const root = $('palette');
  const defs = state.mode === 'levels' ? levelDefRows() : overworldDefRows();
  root.innerHTML = '';
  if (!defs.length) {
    root.innerHTML = '<div class="muted small">No definitions declared yet. Add a definition first.</div>';
    return;
  }
  for (const d of defs) {
    const btn = document.createElement('button');
    btn.className = `pal-item ${state.selected.symbol === d.symbol ? 'active' : ''}`;
    btn.innerHTML = `<span class="pal-sym">${esc(d.symbol)}</span><span class="pal-name">${esc(defLabel(d))}</span>`;
    btn.onclick = () => { state.selected = { symbol: d.symbol, label: defLabel(d), kind: state.mode }; renderPalette(); syncSelectedLabel(); };
    root.appendChild(btn);
  }
  syncSelectedLabel();
}

function syncSelectedLabel() { $('selected-label').textContent = `${state.selected.symbol} (${state.selected.label || ''})`; }

function renderTracking() {
  const root = $('tracking');
  const grid = currentGrid();
  const counts = new Map();
  for (const row of grid) for (const ch of [...row]) counts.set(ch, (counts.get(ch) || 0) + 1);
  const defs = state.mode === 'levels' ? levelDefRows() : overworldDefRows();
  const rows = [];
  for (const d of defs) {
    const count = counts.get(d.symbol) || 0;
    rows.push(`<div class="track-row"><span class="track-sym">${esc(d.symbol)}</span><span class="track-name">${esc(defLabel(d))}</span><span class="track-count">${count}</span></div>`);
  }
  // also show unknown symbols present
  for (const [sym, count] of counts.entries()) {
    if (defs.some(d => d.symbol === sym)) continue;
    if (sym === '.' || sym === ',') continue;
    rows.push(`<div class="track-row warn"><span class="track-sym">${esc(sym)}</span><span class="track-name">undeclared</span><span class="track-count">${count}</span></div>`);
  }
  root.innerHTML = rows.join('') || '<div class="muted small">No definitions.</div>';
}

function updateSourceView() {
  if (state.mode === 'levels') $('source').value = state.level ? serializeLevel(state.level) : '';
  else $('source').value = state.overworld ? serializeOverworldText(state.overworld) : '';
}

function setTool(tool) {
  state.tool = tool;
  for (const id of ['tool-paint','tool-fill','tool-pick','tool-select']) {
    const el = $(id);
    if (el) el.classList.toggle('active', id === `tool-${tool}`);
  }
  setStatus(`Tool: ${tool}`, 'ok');
}

function clone(v) { return JSON.parse(JSON.stringify(v)); }
function currentSnapshot() {
  return {
    mode: state.mode,
    level: state.level ? clone(state.level) : null,
    overworld: state.overworld ? clone(state.overworld) : null,
    selection: state.selection ? clone(state.selection) : null,
    selected: clone(state.selected),
  };
}
function restoreSnapshot(snap) {
  if (!snap) return;
  state.level = snap.level ? clone(snap.level) : null;
  state.overworld = snap.overworld ? clone(snap.overworld) : null;
  state.selection = snap.selection ? clone(snap.selection) : null;
  state.selected = snap.selected ? clone(snap.selected) : state.selected;
  renderMeta(); renderDefEditor(); renderPathGroups(); renderPalette(); drawGrid(); renderTracking(); updateSourceView(); syncSelectedLabel();
}
function pushHistory() {
  state.history.push(currentSnapshot());
  if (state.history.length > state.historyLimit) state.history.shift();
  state.future = [];
}
function undo() {
  if (!state.history.length) { setStatus('Nothing to undo', 'err'); return; }
  const snap = state.history.pop();
  state.future.push(currentSnapshot());
  restoreSnapshot(snap);
  setStatus('Undo', 'ok');
}
function redo() {
  if (!state.future.length) { setStatus('Nothing to redo', 'err'); return; }
  const snap = state.future.pop();
  state.history.push(currentSnapshot());
  restoreSnapshot(snap);
  setStatus('Redo', 'ok');
}

function setZoom(next) {
  state.zoom = Math.max(0.5, Math.min(4, Math.round(next * 100) / 100));
  const label = $('zoom-label');
  if (label) label.textContent = `${Math.round(state.zoom * 100)}%`;
  drawGrid();
}

function cellSize() {
  return Math.max(8, Math.round(18 * state.zoom));
}

function cellFromEvent(ev) {
  const canvas = $('grid-canvas');
  const rect = canvas.getBoundingClientRect();
  const scaleX = canvas.width / rect.width;
  const scaleY = canvas.height / rect.height;
  const cell = cellSize();
  const x = Math.floor(((ev.clientX - rect.left) * scaleX) / cell);
  const y = Math.floor(((ev.clientY - rect.top) * scaleY) / cell);
  return { x, y };
}

function normalizeSelection(a, b) {
  const x1 = Math.min(a.x, b.x), y1 = Math.min(a.y, b.y);
  const x2 = Math.max(a.x, b.x), y2 = Math.max(a.y, b.y);
  return { x: x1, y: y1, w: x2 - x1 + 1, h: y2 - y1 + 1 };
}

function selectionCells() {
  const sel = state.selection;
  if (!sel) return [];
  const out = [];
  for (let y = sel.y; y < sel.y + sel.h; y++) for (let x = sel.x; x < sel.x + sel.w; x++) out.push({ x, y });
  return out;
}

function copySelection(cut = false) {
  const sel = state.selection;
  const grid = currentGrid();
  if (!sel || !grid.length) return;
  const rows = [];
  const empty = '.';
  for (let y = 0; y < sel.h; y++) {
    const srcY = sel.y + y;
    const line = grid[srcY] || '';
    const chars = [...line];
    let row = '';
    for (let x = 0; x < sel.w; x++) row += chars[sel.x + x] ?? empty;
    rows.push(row);
  }
  state.clipboard = { w: sel.w, h: sel.h, rows };
  if (cut) {
    pushHistory();
    const next = grid.slice();
    for (let y = 0; y < sel.h; y++) {
      const yy = sel.y + y; if (yy < 0 || yy >= next.length) continue;
      const chars = [...(next[yy] || '')];
      for (let x = 0; x < sel.w; x++) { const xx = sel.x + x; if (xx >= 0 && xx < chars.length) chars[xx] = empty; }
      next[yy] = chars.join('');
    }
    setCurrentGrid(next);
    if (state.mode === 'levels' && state.level) state.level = normalizeLegend(state.level);
    renderTracking(); updateSourceView();
  }
  setStatus(cut ? 'Cut selection' : 'Copied selection', 'ok');
  drawGrid();
}

function pasteClipboard(anchor) {
  const cb = state.clipboard;
  const grid = currentGrid();
  if (!cb || !grid.length) return;
  pushHistory();
  const at = anchor || state.hover || (state.selection ? { x: state.selection.x, y: state.selection.y } : { x: 0, y: 0 });
  const next = grid.slice();
  for (let y = 0; y < cb.h; y++) {
    const yy = at.y + y; if (yy < 0 || yy >= next.length) continue;
    const chars = [...(next[yy] || '')];
    const row = cb.rows[y] || '';
    for (let x = 0; x < cb.w; x++) {
      const xx = at.x + x; if (xx < 0 || xx >= chars.length) continue;
      chars[xx] = [...row][x] ?? chars[xx];
    }
    next[yy] = chars.join('');
  }
  setCurrentGrid(next);
  if (state.mode === 'levels' && state.level) state.level = normalizeLegend(state.level);
  state.selection = { x: at.x, y: at.y, w: cb.w, h: cb.h };
  renderTracking(); updateSourceView(); drawGrid();
  setStatus('Pasted', 'ok');
}

function floodFillAt(cell, erase = false) {
  const grid = currentGrid();
  const { x, y } = cell;
  if (y < 0 || y >= grid.length) return;
  const row = grid[y] || '';
  const charsRow = [...row];
  if (x < 0 || x >= charsRow.length) return;
  const target = charsRow[x];
  const replacement = erase ? '.' : (state.selected.symbol || '.');
  if (target === replacement) return;
  if (!erase) {
    const defs = state.mode === 'levels' ? levelDefRows() : overworldDefRows();
    if (!defs.some(d => d.symbol === replacement) && replacement !== '.' && replacement !== ',') {
      setStatus(`Declare definition for symbol "${replacement}" before placing.`, 'err');
      return;
    }
  }
  pushHistory();
  const next = grid.map((line) => [...line]);
  const h = next.length;
  const w = next[0]?.length || 0;
  const stack = [[x, y]];
  let changed = 0;
  while (stack.length) {
    const [cx, cy] = stack.pop();
    if (cy < 0 || cy >= h || cx < 0 || cx >= w) continue;
    if (next[cy][cx] !== target) continue;
    next[cy][cx] = replacement;
    changed++;
    stack.push([cx + 1, cy], [cx - 1, cy], [cx, cy + 1], [cx, cy - 1]);
    if (changed > 200000) break; // safety
  }
  setCurrentGrid(next.map((r) => r.join('')));
  if (state.mode === 'levels' && state.level) state.level = normalizeLegend(state.level);
  drawGrid(); renderTracking(); updateSourceView();
  setStatus(`Filled ${changed} cell(s)`, 'ok');
}

function pickAt(cell) {
  const grid = currentGrid();
  if (cell.y < 0 || cell.y >= grid.length) return;
  const chars = [...(grid[cell.y] || '')];
  if (cell.x < 0 || cell.x >= chars.length) return;
  const symbol = chars[cell.x];
  const defs = state.mode === 'levels' ? levelDefRows() : overworldDefRows();
  const def = defs.find(d => d.symbol === symbol);
  if (def) {
    state.selected = { symbol: def.symbol, label: defLabel(def), kind: state.mode };
    renderPalette();
    setStatus(`Picked ${symbol}`, 'ok');
  } else {
    state.selected = { symbol, label: `undeclared ${symbol}`, kind: state.mode };
    syncSelectedLabel();
    setStatus(`Picked undeclared symbol "${symbol}" (declare it before painting)`, 'err');
  }
  drawGrid();
}

function colorForSymbol(ch) {
  if (state.mode === 'levels') {
    const def = levelDefRows().find(d => d.symbol === ch);
    const value = def?.value || (ALL_ENTRIES.find(x=>x.defaultSymbol===ch)?.legendValue || '');
    const e = ALL_ENTRIES.find(x => x.legendValue === value) || ALL_ENTRIES.find(x => x.defaultSymbol === ch);
    if (!e) return ch === '.' ? '#1a1f2e' : '#8b5cf6';
    switch (e.kind) {
      case 'block': return ({ 'block:empty':'#1a1f2e','block:ground':'#7c4a22','block:block':'#b86a2b','block:platform':'#8b8f98','block:crate':'#d2a34a','block:breakable_stone':'#8a7f72','block:stone':'#666a72','block:ladder':'#c7a05a','block:water':'#2f7fd6','block:invisible':'#4b5563','block:sign':'#9c6b3d','block:flag_top':'#f2d24b','block:flag_bottom':'#d8d8d8' }[e.legendValue] || '#94a3b8');
      case 'marker': return e.id === 'player' ? '#4ade80' : '#facc15';
      case 'enemy': return '#ef4444';
      case 'item': return '#22d3ee';
      default: return '#94a3b8';
    }
  }
  const def = overworldDefRows().find(d => d.symbol === ch);
  const d = def?.def || {};
  if (d.top === 'stage') return '#f59e0b';
  if (d.top === 'house' || d.spawn === 'true') return '#d97706';
  if (d.layer === 'path') return '#c89a5a';
  if (d.layer === 'mountain') return '#8a7a6a';
  if (d.layer === 'rock') return '#6f7884';
  if (d.layer === 'tree') return '#3f8a3a';
  if (d.layer === 'palm') return '#65a30d';
  return ({ empty:'#1b4d8f', grass:'#5ea44a', sand:'#d8c37a', water:'#2a72c9', stone:'#7d8793', dirt:'#8b5a2b', street:'#9ca3af' }[d.base] || (ch==='.'?'#1b4d8f':'#94a3b8'));
}

function drawGrid() {
  const canvas = $('grid-canvas');
  const grid = currentGrid();
  const rows = grid.length || 1;
  const cols = Math.max(1, ...grid.map((l) => [...l].length), 1);
  const cell = cellSize();
  canvas.width = cols * cell;
  canvas.height = rows * cell;
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.font = `${Math.max(8, Math.floor(cell * 0.55))}px monospace`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  const selectedSymbol = state.selected?.symbol;
  for (let y = 0; y < rows; y++) {
    const line = grid[y] || '';
    for (let x = 0; x < cols; x++) {
      const ch = line[x] || '.';
      ctx.fillStyle = colorForSymbol(ch);
      ctx.fillRect(x * cell, y * cell, cell, cell);
      if (selectedSymbol && ch === selectedSymbol && ch !== '.' && ch !== ',') {
        ctx.fillStyle = 'rgba(255,255,255,0.18)';
        ctx.fillRect(x * cell, y * cell, cell, cell);
      }
      ctx.strokeStyle = 'rgba(255,255,255,0.08)';
      ctx.strokeRect(x * cell + 0.5, y * cell + 0.5, cell - 1, cell - 1);
      if (ch !== '.' && ch !== ',') {
        ctx.fillStyle = 'rgba(0,0,0,0.55)';
        ctx.fillText(ch, x * cell + cell / 2, y * cell + cell / 2 + 0.5);
      }
    }
  }

  // Selection
  if (state.selection) {
    const s = state.selection;
    ctx.strokeStyle = '#60a5fa';
    ctx.lineWidth = 2;
    ctx.strokeRect(s.x * cell + 1, s.y * cell + 1, s.w * cell - 2, s.h * cell - 2);
    ctx.fillStyle = 'rgba(96,165,250,0.12)';
    ctx.fillRect(s.x * cell + 1, s.y * cell + 1, s.w * cell - 2, s.h * cell - 2);
    ctx.lineWidth = 1;
  }

  // Hover
  if (state.hover && state.hover.x >= 0 && state.hover.y >= 0 && state.hover.x < cols && state.hover.y < rows) {
    const h = state.hover;
    ctx.strokeStyle = '#fbbf24';
    ctx.lineWidth = 2;
    ctx.strokeRect(h.x * cell + 1, h.y * cell + 1, cell - 2, cell - 2);
    ctx.lineWidth = 1;
  }

  $('map-size').textContent = `${cols} x ${rows}`;
  const w = $('map-width'); const h = $('map-height');
  if (w && document.activeElement !== w) w.value = String(cols);
  if (h && document.activeElement !== h) h.value = String(rows);
}

function paintAtCell(cell, erase = false, recordHistory = true) {
  const grid = currentGrid();
  const { x, y } = cell;
  if (y < 0 || y >= grid.length) return false;
  const line = grid[y] || '';
  const chars = [...line];
  if (x < 0 || x >= chars.length) return false;
  const empty = '.';
  const ch = erase ? empty : (state.selected.symbol || empty);
  if (!erase) {
    const defs = state.mode === 'levels' ? levelDefRows() : overworldDefRows();
    if (!defs.some(d => d.symbol === ch) && ch !== '.' && ch !== ',') {
      setStatus(`Declare definition for symbol "${ch}" before placing.`, 'err');
      return false;
    }
  }
  if (chars[x] === ch) return false;
  if (recordHistory) pushHistory();
  chars[x] = ch;
  const next = grid.slice();
  next[y] = chars.join('');
  setCurrentGrid(next);
  if (state.mode === 'levels' && state.level) {
    state.level = normalizeLegend(state.level);
  }
  drawGrid();
  renderTracking();
  updateSourceView();
  return true;
}

function setupCanvas() {
  const canvas = $('grid-canvas');
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('mousedown', (ev) => {
    const cell = cellFromEvent(ev);
    state.hover = cell;
    if (state.tool === 'pick') {
      pickAt(cell);
      return;
    }
    if (state.tool === 'fill') {
      floodFillAt(cell, ev.button === 2);
      return;
    }
    if (state.tool === 'select') {
      state.selectionStart = cell;
      state.selection = { x: cell.x, y: cell.y, w: 1, h: 1 };
      state.painting = true;
      drawGrid();
      return;
    }
    // paint
    state.painting = true;
    state.erase = ev.button === 2;
    state._strokeHistoryPushed = false;
    const changed = paintAtCell(cell, state.erase, !state._strokeHistoryPushed);
    if (changed) state._strokeHistoryPushed = true;
  });
  window.addEventListener('mouseup', () => { state.painting = false; state.erase = false; state.selectionStart = null; state._strokeHistoryPushed = false; });
  canvas.addEventListener('mousemove', (ev) => {
    const cell = cellFromEvent(ev);
    state.hover = cell;
    if (state.painting && state.tool === 'select' && state.selectionStart) {
      state.selection = normalizeSelection(state.selectionStart, cell);
      drawGrid();
      return;
    }
    if (state.painting && state.tool === 'paint') {
      const changed = paintAtCell(cell, state.erase, !state._strokeHistoryPushed);
      if (changed) state._strokeHistoryPushed = true;
      return;
    }
    drawGrid();
  });
  canvas.addEventListener('mouseleave', () => { state.hover = null; if (!state.painting) drawGrid(); });
  canvas.addEventListener('wheel', (ev) => {
    if (!ev.ctrlKey && !ev.metaKey) return;
    ev.preventDefault();
    const delta = ev.deltaY < 0 ? 0.1 : -0.1;
    setZoom(state.zoom + delta);
  }, { passive: false });
}

async function loadLevels() {
  const data = await api('/api/levels');
  state.levels = data.levels || [];
  renderLevelList();
}

async function loadLevel(id) {
  const data = await api(`/api/level?id=${encodeURIComponent(id)}`);
  state.currentLevelId = id;
  state.level = { meta: data.meta, legend: data.legend, signs: data.signs, grid: data.grid, width: data.width, height: data.height };
  state.history = []; state.future = [];
  setEditorTitle(); renderMeta(); renderDefEditor(); renderLevelList(); renderPalette(); drawGrid(); renderTracking(); updateSourceView();
  setStatus(`Loaded ${id}`, 'ok');
}

async function loadOverworld() {
  const data = await api('/api/overworld');
  state.overworld = { source: data.source, meta: data.meta, legend: data.legend || [], pathGroups: data.pathGroups || [], grid: data.grid || [], width: data.width, height: data.height };
  state.history = []; state.future = [];
  setEditorTitle(); renderMeta(); renderDefEditor(); renderPathGroups(); renderPalette(); drawGrid(); renderTracking(); updateSourceView();
  setStatus('Loaded overworld', 'ok');
}

function renderPathGroups() {
  const root = $('path-groups');
  const groups = state.overworld?.pathGroups || [];
  root.innerHTML = groups.map((g, i) => `
    <div class="def-row path-row">
      <input data-pg="${i}" data-k="name" value="${esc(g.name||'')}" placeholder="after_1x1" />
      <select data-pg="${i}" data-k="locked"><option value="false" ${g.props?.locked!=='true'?'selected':''}>locked=false</option><option value="true" ${g.props?.locked==='true'?'selected':''}>locked=true</option></select>
      <input data-pg="${i}" data-k="unlock_on_cleared" value="${esc(g.props?.unlock_on_cleared||'')}" placeholder="unlock_on_cleared (1x1)" />
      <button class="btn small danger" data-pg-del="${i}">✕</button>
    </div>`).join('') || '<div class="muted small">No path groups.</div>';
  root.querySelectorAll('[data-pg]').forEach(el => el.addEventListener('change', () => {
    const i = Number(el.dataset.pg); const k = el.dataset.k; const g = state.overworld.pathGroups[i]; if (!g) return;
    pushHistory();
    if (k === 'name') g.name = el.value.trim();
    else { g.props = { ...(g.props||{}) }; if (el.value==='') delete g.props[k]; else g.props[k] = el.value; }
    updateSourceView();
  }));
  root.querySelectorAll('[data-pg-del]').forEach(btn => btn.addEventListener('click', () => { pushHistory(); state.overworld.pathGroups.splice(Number(btn.dataset.pgDel),1); renderPathGroups(); updateSourceView(); }));
}

async function saveCurrent() {
  if (state.mode === 'levels') {
    if (!state.currentLevelId || !state.level) return;
    readMetaIntoState();
    state.level = normalizeLegend(state.level);
    const source = serializeLevel(state.level);
    const res = await api('/api/level', { method: 'PUT', body: JSON.stringify({ id: state.currentLevelId, source, meta: state.level.meta }) });
    state.level = res.level;
    setEditorTitle(); renderMeta(); renderDefEditor(); renderPalette(); drawGrid(); renderTracking(); updateSourceView();
    setStatus(`Saved ${state.currentLevelId} to source and synced levels.rs`, 'ok');
    await loadLevels();
  } else {
    if (!state.overworld) return;
    readMetaIntoState();
    const overworld = { meta: state.overworld.meta, legend: state.overworld.legend, pathGroups: state.overworld.pathGroups, grid: state.overworld.grid };
    const res = await api('/api/overworld', { method: 'PUT', body: JSON.stringify({ overworld }) });
    state.overworld = { ...state.overworld, ...res, source: res.source };
    setEditorTitle(); renderMeta(); renderDefEditor(); renderPathGroups(); renderPalette(); drawGrid(); renderTracking(); updateSourceView();
    setStatus('Saved overworld to source', 'ok');
  }
}

async function createLevel() {
  const id = $('new-id').value.trim();
  if (!id) throw new Error('Level ID is required');
  await api('/api/level', { method: 'POST', body: JSON.stringify({ id, name: $('new-name').value.trim() || id, world: $('new-world').value.trim() || 'green_hills', background: $('new-bg').value.trim() || 'hills_day', music: $('new-music').value.trim() || 'stage_theme', stage: Number($('new-stage').value || 1), width: Number($('new-width').value || 60), height: Number($('new-height').value || 18), groundRows: 2 }) });
  await loadLevels(); await loadLevel(id);
  setStatus(`Created ${id}`, 'ok');
}

function addDefinition() {
  if (state.mode === 'levels') {
    if (!state.level) return;
    // pick first unused symbol
    const used = new Set(state.level.legend.map(e=>e.symbol));
    const sym = 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'.split('').find(c => !used.has(c)) || '?';
    pushHistory();
    state.level.legend.push({ symbol: sym, value: 'block:ground' });
    renderDefEditor(); renderPalette(); renderTracking(); updateSourceView();
  } else {
    if (!state.overworld) return;
    const used = new Set(state.overworld.legend.map(e=>e.symbol));
    const sym = 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'.split('').find(c => !used.has(c)) || 'x';
    pushHistory();
    state.overworld.legend.push({ symbol: sym, def: { base: 'grass', layer: 'path' } });
    renderDefEditor(); renderPalette(); renderTracking(); updateSourceView();
  }
}

function bind() {
  $('mode-levels').onclick = async () => { state.mode='levels'; $('mode-levels').classList.add('active'); $('mode-overworld').classList.remove('active'); $('levels-list').classList.remove('hidden'); $('overworld-side').classList.add('hidden'); $('sidebar-title').textContent='Levels'; setEditorTitle(); renderMeta(); renderDefEditor(); renderPalette(); drawGrid(); renderTracking(); updateSourceView(); if (state.currentLevelId) await loadLevel(state.currentLevelId); };
  $('mode-overworld').onclick = async () => { state.mode='overworld'; $('mode-overworld').classList.add('active'); $('mode-levels').classList.remove('active'); $('levels-list').classList.add('hidden'); $('overworld-side').classList.remove('hidden'); $('sidebar-title').textContent='Overworld'; setEditorTitle(); renderMeta(); await loadOverworld(); };
  $('refresh-btn').onclick = () => run(async () => { await loadLevels(); if (state.mode==='overworld') await loadOverworld(); else if (state.currentLevelId) await loadLevel(state.currentLevelId); });
  $('save-btn').onclick = () => run(saveCurrent);
  $('normalize-btn').onclick = () => run(async () => {
    if (state.mode === 'levels') {
      if (!state.level) return;
      readMetaIntoState(); state.level = normalizeLegend(state.level); renderDefEditor(); renderPalette(); drawGrid(); renderTracking(); updateSourceView(); setStatus('Normalized (not saved yet)', 'ok');
    } else { await loadOverworld(); }
  });
  $('create-level').onclick = () => run(createLevel);
  $('add-def').onclick = () => addDefinition();
  $('dedupe-defs').onclick = () => {
    const normalizeKey = (obj) => JSON.stringify(obj, Object.keys(obj || {}).sort());
    const remapGrid = (grid, remap) => grid.map((line) => [...line].map((ch) => remap.get(ch) || ch).join(''));

    if (state.mode === 'levels') {
      if (!state.level) return;
      pushHistory();
      const before = state.level.legend.length;
      const kept = [];
      const remap = new Map();
      const seen = new Map();
      for (const entry of (state.level.legend || [])) {
        const key = JSON.stringify({
          value: entry.value || '',
          texts: entry.texts || null,
        });
        if (seen.has(key)) {
          remap.set(entry.symbol, seen.get(key));
          continue;
        }
        seen.set(key, entry.symbol);
        kept.push(entry);
      }
      state.level.legend = kept;
      if (remap.size) state.level.grid = remapGrid(state.level.grid || [], remap);
      if (remap.has(state.selected?.symbol)) state.selected.symbol = remap.get(state.selected.symbol);
      state.level = normalizeLegend(state.level);
      renderDefEditor(); renderPalette(); renderTracking(); updateSourceView(); drawGrid();
      setStatus(`Merged ${before - state.level.legend.length} duplicate definition(s) and updated map placements`, 'ok');
    } else {
      if (!state.overworld) return;
      pushHistory();
      const before = state.overworld.legend.length;
      const kept = [];
      const remap = new Map();
      const seen = new Map();
      for (const entry of (state.overworld.legend || [])) {
        const def = entry.def || {};
        const key = normalizeKey(def);
        if (seen.has(key)) {
          remap.set(entry.symbol, seen.get(key));
          continue;
        }
        seen.set(key, entry.symbol);
        kept.push(entry);
      }
      state.overworld.legend = kept;
      if (remap.size) state.overworld.grid = remapGrid(state.overworld.grid || [], remap);
      if (remap.has(state.selected?.symbol)) state.selected.symbol = remap.get(state.selected.symbol);
      renderDefEditor(); renderPalette(); renderTracking(); updateSourceView(); drawGrid();
      setStatus(`Merged ${before - state.overworld.legend.length} duplicate definition(s) and updated map placements`, 'ok');
    }
  };
  $('add-path-group').onclick = () => { if (!state.overworld) return; pushHistory(); state.overworld.pathGroups.push({ name: 'new_group', props: { locked:'true', unlock_on_cleared:'1x1' } }); renderPathGroups(); updateSourceView(); };
  $('tool-paint').onclick = () => setTool('paint');
  $('tool-fill').onclick = () => setTool('fill');
  $('tool-pick').onclick = () => setTool('pick');
  $('tool-select').onclick = () => setTool('select');
  $('zoom-in').onclick = () => setZoom(state.zoom + 0.1);
  $('zoom-out').onclick = () => setZoom(state.zoom - 0.1);
  $('undo-btn').onclick = () => undo();
  $('redo-btn').onclick = () => redo();
  window.addEventListener('keydown', (ev) => {
    const tag = (ev.target?.tagName || '').toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'select' || ev.target?.isContentEditable) return;
    const k = ev.key.toLowerCase();
    if ((ev.ctrlKey || ev.metaKey) && k === 'z' && !ev.shiftKey) { ev.preventDefault(); undo(); }
    else if ((ev.ctrlKey || ev.metaKey) && (k === 'y' || (k === 'z' && ev.shiftKey))) { ev.preventDefault(); redo(); }
    else if ((ev.ctrlKey || ev.metaKey) && k === 'c') { ev.preventDefault(); copySelection(false); }
    else if ((ev.ctrlKey || ev.metaKey) && k === 'x') { ev.preventDefault(); copySelection(true); }
    else if ((ev.ctrlKey || ev.metaKey) && k === 'v') { ev.preventDefault(); pasteClipboard(); }
    else if (ev.key === '+' || ev.key === '=') { setZoom(state.zoom + 0.1); }
    else if (ev.key === '-') { setZoom(state.zoom - 0.1); }
    else if (k === 'b') { setTool('paint'); }
    else if (k === 'f') { setTool('fill'); }
    else if (k === 'i') { setTool('pick'); }
    else if (k === 'm') { setTool('select'); }
  });
  $('resize-map').onclick = () => run(async () => {
    const grid = currentGrid();
    if (!grid.length) return;
    const newW = Math.max(1, parseInt($('map-width').value || '1', 10) || 1);
    const newH = Math.max(1, parseInt($('map-height').value || '1', 10) || 1);
    const empty = state.mode === 'levels' ? '.' : '.';
    pushHistory();
    const next = [];
    for (let y = 0; y < newH; y++) {
      const old = grid[y] || '';
      const chars = [...old];
      while (chars.length < newW) chars.push(empty);
      next.push(chars.slice(0, newW).join(''));
    }
    setCurrentGrid(next);
    if (state.mode === 'levels' && state.level) state.level = normalizeLegend(state.level);
    drawGrid(); renderTracking(); updateSourceView();
    setStatus(`Resized map to ${newW}x${newH} (not saved yet)`, 'ok');
  });
  $('source').addEventListener('change', () => run(async () => {
    pushHistory();
    if (state.mode === 'levels') {
      state.level = normalizeLegend(parseLevelText($('source').value));
      renderMeta(); renderDefEditor(); renderPalette(); drawGrid(); renderTracking(); setStatus('Source parsed (not saved yet)', 'ok');
    } else {
      const parsed = parseOverworldText($('source').value);
      state.overworld = { ...state.overworld, ...parsed, source: $('source').value };
      renderMeta(); renderDefEditor(); renderPathGroups(); renderPalette(); drawGrid(); renderTracking(); setStatus('Overworld source parsed (not saved yet)', 'ok');
    }
  }));
}

async function run(fn) { try { await fn(); } catch (e) { console.error(e); setStatus(String(e?.message || e), 'err'); } }

async function main() {
  bind(); setupCanvas();
  state.palette = await api('/api/palette');
  await loadLevels();
  renderDefEditor(); renderPalette(); syncSelectedLabel(); renderMeta();
  if (state.levels.length) await loadLevel(state.levels[0]);
  setStatus('Ready. Declare definitions, select one, then paint. Save writes source files.', 'ok');
}
main().catch((e) => setStatus(String(e?.message || e), 'err'));
