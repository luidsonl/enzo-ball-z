export const tones = {
  // Tones are the smallest sound units (synth settings). Arrays/sequences reference them.
  blip: { wave: 'square', vol: 0.35, env: { a: 0.005, d: 0.03, s: 0.4, r: 0.03 } },
  jump: { wave: 'square', vol: 0.35, env: { a: 0.005, d: 0.05, s: 0.3, r: 0.04 } },
  coin: { wave: 'square', vol: 0.3, env: { a: 0.005, d: 0.04, s: 0.4, r: 0.05 } },
  hit: { wave: 'noise', vol: 0.4, env: { a: 0.001, d: 0.06, s: 0.1, r: 0.03 } },
  bass: { wave: 'triangle', vol: 0.45, env: { a: 0.01, d: 0.05, s: 0.7, r: 0.05 } },
  lead: { wave: 'square', vol: 0.24, env: { a: 0.01, d: 0.05, s: 0.5, r: 0.06 } },
  lead2: { wave: 'triangle', vol: 0.22, env: { a: 0.01, d: 0.06, s: 0.55, r: 0.08 } },
  pad: { wave: 'sine', vol: 0.18, env: { a: 0.03, d: 0.08, s: 0.8, r: 0.12 } },
  kick: { wave: 'triangle', vol: 0.28, env: { a: 0.001, d: 0.05, s: 0.05, r: 0.04 } },
  snare: { wave: 'noise', vol: 0.16, env: { a: 0.001, d: 0.05, s: 0.02, r: 0.03 } },
  hihat: { wave: 'noise', vol: 0.08, env: { a: 0.001, d: 0.015, s: 0.0, r: 0.01 } },
  tom: { wave: 'triangle', vol: 0.2, env: { a: 0.001, d: 0.08, s: 0.05, r: 0.05 } },
};
