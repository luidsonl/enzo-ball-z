export const tones = {
  // Tones are the smallest sound units (synth settings). Arrays/sequences reference them.
  blip: { wave: 'square', vol: 0.35, env: { a: 0.005, d: 0.03, s: 0.4, r: 0.03 } },
  jump: { wave: 'square', vol: 0.35, env: { a: 0.005, d: 0.05, s: 0.3, r: 0.04 } },
  coin: { wave: 'square', vol: 0.3, env: { a: 0.005, d: 0.04, s: 0.4, r: 0.05 } },
  hit: { wave: 'noise', vol: 0.4, env: { a: 0.001, d: 0.06, s: 0.1, r: 0.03 } },
  bass: { wave: 'triangle', vol: 0.45, env: { a: 0.01, d: 0.05, s: 0.7, r: 0.05 } },
  lead: { wave: 'square', vol: 0.25, env: { a: 0.01, d: 0.05, s: 0.5, r: 0.06 } },
};
