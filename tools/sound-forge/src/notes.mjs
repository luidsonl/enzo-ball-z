const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
const ALIASES = { Db: 'C#', Eb: 'D#', Gb: 'F#', Ab: 'G#', Bb: 'A#' };

export function noteToFreq(note) {
  if (note == null || note === '-' || note === 'REST' || note === 'rest') return 0;
  if (typeof note === 'number') return note;
  const m = String(note).trim().match(/^([A-Ga-g])([#b]?)(-?\d+)$/);
  if (!m) throw new Error(`Invalid note: ${note}`);
  const name = (m[1].toUpperCase() + (m[2] || '')).replace(/[A-G]b/, (s) => ALIASES[s] || s);
  const idx = NAMES.indexOf(name);
  if (idx < 0) throw new Error(`Invalid note: ${note}`);
  const octave = Number(m[3]);
  const midi = (octave + 1) * 12 + idx;
  return 440 * Math.pow(2, (midi - 69) / 12);
}

export function clamp(v, min, max) {
  return Math.max(min, Math.min(max, v));
}
