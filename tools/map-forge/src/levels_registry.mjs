import fs from 'node:fs';
import path from 'node:path';

function levelConstName(id) {
  // 1x1 -> LEVEL_1X1, sandbox_flat -> LEVEL_SANDBOX_FLAT
  const raw = id.replace(/[^a-zA-Z0-9]+/g, '_').toUpperCase();
  if (/^[0-9]/.test(raw)) return `LEVEL_${raw}`;
  if (raw.startsWith('LEVEL_')) return raw;
  return `LEVEL_${raw}`;
}

function isStageLevelId(id) {
  return /^\d+x\d+$/.test(id);
}

export function scanLevelFiles(assetsLevelsDir) {
  if (!fs.existsSync(assetsLevelsDir)) return [];
  return fs.readdirSync(assetsLevelsDir)
    .filter((f) => f.endsWith('.txt'))
    .map((f) => path.basename(f, '.txt'))
    .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
}

export function generateLevelsRs(ids) {
  const lines = [];
  lines.push('//! Níveis embutidos no binário (sem IO no core).');
  lines.push('');
  for (const id of ids) {
    const c = levelConstName(id);
    lines.push(`pub const ${c}: &str = include_str!("../../../assets/levels/${id}.txt");`);
  }
  // Keep old names for compatibility if present.
  const compat = [
    ['1x1','LEVEL_1'],['1x2','LEVEL_2'],['1x3','LEVEL_3'],['1x4','LEVEL_4'],
    ['1x5','LEVEL_5'],['1x6','LEVEL_6'],['1x7','LEVEL_7'],['1x8','LEVEL_8'],
  ];
  const hasCompat = compat.some(([id]) => ids.includes(id));
  if (hasCompat) {
    lines.push('');
    lines.push('// Backward-compatible aliases.');
    for (const [id, alias] of compat) {
      if (ids.includes(id)) lines.push(`pub const ${alias}: &str = ${levelConstName(id)};`);
    }
  }
  if (ids.includes('sandbox_flat')) {
    lines.push(`pub const SANDBOX_LEVEL: &str = ${levelConstName('sandbox_flat')};`);
  }

  lines.push('');
  lines.push('pub fn level_by_source(source: &str) -> Option<&\'static str> {');
  lines.push('    match source.trim() {');
  for (const id of ids) {
    const c = levelConstName(id);
    if (isStageLevelId(id)) {
      const [, n] = id.match(/^(\d+)x(\d+)$/) || [];
      const aliases = [`"assets/levels/${id}.txt"`, `"${id}"`];
      // keep old levelN alias for 1xN
      if (n === '1') {
        const m = id.match(/^\d+x(\d+)$/);
        if (m) aliases.push(`"level${m[1]}"`);
      }
      lines.push(`        ${aliases.join(' | ')} => Some(${c}),`);
    } else if (id === 'sandbox_flat') {
      lines.push(`        "assets/levels/${id}.txt" | "${id}" | "SANDBOX_LEVEL" => Some(${c}),`);
    } else {
      lines.push(`        "assets/levels/${id}.txt" | "${id}" => Some(${c}),`);
    }
  }
  lines.push('        _ => None,');
  lines.push('    }');
  lines.push('}');
  lines.push('');

  // Also expose a list for debug tooling.
  lines.push('pub const LEVEL_IDS: &[&str] = &[');
  for (const id of ids.filter(isStageLevelId)) lines.push(`    "${id}",`);
  lines.push('];');
  lines.push('');

  return lines.join('\n');
}

export function syncLevelsRegistry(rootDir) {
  const levelsDir = path.join(rootDir, 'assets/levels');
  const ids = scanLevelFiles(levelsDir);
  const rs = generateLevelsRs(ids);
  const outPath = path.join(rootDir, 'crates/enzo-core/src/levels.rs');
  fs.writeFileSync(outPath, rs);
  return { ids, outPath };
}
