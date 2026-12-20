export const BLOCKS = [
  { id: 'empty', defaultSymbol: '.', label: 'Empty' },
  { id: 'ground', defaultSymbol: '#', label: 'Ground' },
  { id: 'block', defaultSymbol: 'B', label: 'Brick block' },
  { id: 'platform', defaultSymbol: '=', label: 'Platform' },
  { id: 'crate', defaultSymbol: 'C', label: 'Crate' },
  { id: 'breakable_stone', defaultSymbol: 'X', label: 'Breakable stone' },
  { id: 'stone', defaultSymbol: 'O', label: 'Stone' },
  { id: 'ladder', defaultSymbol: 'H', label: 'Ladder' },
  { id: 'water', defaultSymbol: 'W', label: 'Water' },
  { id: 'invisible', defaultSymbol: 'I', label: 'Invisible block' },
  { id: 'sign', defaultSymbol: '?', label: 'Sign' },
  { id: 'flag_top', defaultSymbol: '^', label: 'Flag top' },
  { id: 'flag_bottom', defaultSymbol: '|', label: 'Flag bottom' },
];

export const MARKERS = [
  { id: 'player', defaultSymbol: 'P', label: 'Player spawn' },
  { id: 'flag', defaultSymbol: 'F', label: 'Flag marker' },
];

export const ENEMIES = [
  { id: 'slime', defaultSymbol: 'S', label: 'Slime' },
  { id: 'betabot', defaultSymbol: 'R', label: 'Betabot' },
  { id: 'enemy', defaultSymbol: 'E', label: 'Generic enemy' },
];

export const ITEMS = [
  { id: 'nutella', defaultSymbol: 'N', label: 'Enzotella/Nutella big' },
  { id: 'wine_cup', defaultSymbol: 'V', label: 'Wine cup' },
  { id: 'smart_watch', defaultSymbol: 'K', label: 'Smart watch' },
  { id: 'enzotella_gun', defaultSymbol: 'G', label: 'Enzotella gun' },
  { id: 'flying_cape', defaultSymbol: 'M', label: 'Flying cape' },
];

export const ALL_ENTRIES = [
  ...BLOCKS.map((x) => ({ ...x, kind: 'block', legendValue: `block:${x.id}` })),
  ...MARKERS.map((x) => ({ ...x, kind: 'marker', legendValue: `marker:${x.id}` })),
  ...ENEMIES.map((x) => ({ ...x, kind: 'enemy', legendValue: `enemy:${x.id}` })),
  ...ITEMS.map((x) => ({ ...x, kind: 'item', legendValue: `item:${x.id}` })),
];

const SYMBOL_POOL = [
  '.', '#', '=', 'B', 'C', 'X', 'O', 'H', 'W', 'I', '?', '^', '|',
  'P', 'F', 'S', 'R', 'E', 'N', 'V', 'K', 'G', 'M',
  'A','D','J','L','Q','T','U','Y','Z','a','b','c','d','e','f','g','h','i','j','k','l','m','n','o','p','q','r','s','t','u','v','w','x','y','z',
  '0','1','2','3','4','5','6','7','8','9','!','@','$','%','&','*','+','-','~',
];

export function defaultSymbolFor(legendValue) {
  const found = ALL_ENTRIES.find((e) => e.legendValue === legendValue);
  return found?.defaultSymbol ?? null;
}

export function entryForLegendValue(legendValue) {
  return ALL_ENTRIES.find((e) => e.legendValue === legendValue) ?? null;
}

export function pickSymbol(usedSymbols, preferred, legendValue) {
  if (preferred && !usedSymbols.has(preferred)) return preferred;
  const def = defaultSymbolFor(legendValue);
  if (def && !usedSymbols.has(def)) return def;
  for (const sym of SYMBOL_POOL) {
    if (!usedSymbols.has(sym)) return sym;
  }
  throw new Error(`No symbol available for ${legendValue}`);
}
