export const BLOCKS = [
  { id: 'empty', defaultSymbol: '.', label: 'Empty' },
  { id: 'ground', defaultSymbol: '#', label: 'Ground' },
  { id: 'block', defaultSymbol: 'B', label: 'Brick block' },
  { id: 'platform', defaultSymbol: '=', label: 'Platform' },
  { id: 'crate', defaultSymbol: 'C', label: 'Crate' },
  { id: 'breakable_stone', defaultSymbol: 'S', label: 'Breakable stone' },
  { id: 'ladder', defaultSymbol: 'H', label: 'Ladder' },
  { id: 'water', defaultSymbol: '~', label: 'Water' },
  { id: 'invisible_block', defaultSymbol: 'X', label: 'Invisible block' },
  { id: 'sign', defaultSymbol: '?', label: 'Sign' },
  { id: 'flag_top', defaultSymbol: '^', label: 'Flag top' },
  { id: 'flag_bottom', defaultSymbol: '|', label: 'Flag bottom' },
];

export const MARKERS = [
  { id: 'player', defaultSymbol: 'P', label: 'Player spawn' },
  { id: 'flag', defaultSymbol: 'F', label: 'Flag marker' },
];

export const ENEMIES = [
  { id: 'slime', defaultSymbol: 'E', label: 'Slime' },
  { id: 'giant_slime', defaultSymbol: 'G', label: 'Giant slime' },
  { id: 'betabot_jumper', defaultSymbol: 'J', label: 'Betabot jumper' },
  { id: 'betabot_puncher', defaultSymbol: 'N', label: 'Betabot puncher' },
  { id: 'betabot_flyer', defaultSymbol: 'Y', label: 'Betabot flyer' },
  { id: 'betabot_enzotella', defaultSymbol: 'U', label: 'Betabot Enzotella' },
  { id: 'betabot_mogger', defaultSymbol: 'M', label: 'Betabot mogger' },
  { id: 'betabot_screamer', defaultSymbol: 'R', label: 'Betabot screamer' },
];

export const ITEMS = [
  { id: 'enzotella_gun', defaultSymbol: 'g', label: 'Enzotella Gun' },
  { id: 'sneakers_67', defaultSymbol: 's', label: '67 Sneakers' },
  { id: 'enzotella_big', defaultSymbol: 'Z', label: 'Big Enzotella' },
  { id: 'enzotella_medium', defaultSymbol: 'z', label: 'Medium Enzotella' },
  { id: 'enzotella_small', defaultSymbol: 'e', label: 'Small Enzotella' },
  { id: 'headphone', defaultSymbol: 'h', label: 'Headphone' },
  { id: 'flying_cape', defaultSymbol: 'c', label: 'Flying Cape' },
  { id: 'smart_watch', defaultSymbol: 'K', label: 'Smart Watch' },
  { id: 'mogger_gun', defaultSymbol: 'm', label: 'Mogger Gun' },
  { id: 'wine_cup', defaultSymbol: 'W', label: 'Wine Cup' },
];

export const ALL_ENTRIES = [
  ...BLOCKS.map((x) => ({ ...x, kind: 'block', legendValue: `block:${x.id}` })),
  ...MARKERS.map((x) => ({ ...x, kind: 'marker', legendValue: `marker:${x.id}` })),
  ...ENEMIES.map((x) => ({ ...x, kind: 'enemy', legendValue: `enemy:${x.id}` })),
  ...ITEMS.map((x) => ({ ...x, kind: 'item', legendValue: `item:${x.id}` })),
];

const SYMBOL_POOL = [
  '.', '#', '=', 'B', 'C', 'X', 'O', 'H', '~', 'I', '?', '^', '|',
  'P', 'F', 'S', 'R', 'E', 'N', 'V', 'K', 'G', 'M', 'J', 'U', 'Y', 'W', 'Z',
  'A','D','L','Q','T','a','b','c','d','e','f','g','h','i','j','k','l','m','n','o','p','q','r','s','t','u','v','w','x','y','z',
  '0','1','2','3','4','5','6','7','8','9','!','@','$','%','&','*','+','-',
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
