import { noteToFreq, clamp } from './notes.mjs';

function makeRng(seed = 1) {
  let x = seed >>> 0;
  return () => {
    x ^= x << 13; x >>>= 0;
    x ^= x >>> 17; x >>>= 0;
    x ^= x << 5; x >>>= 0;
    return (x >>> 0) / 0xffffffff;
  };
}
const defaultRng = makeRng(0xC0FFEE);

export function oscSample(wave, phase, rng = defaultRng) {
  const p = ((phase % 1) + 1) % 1;
  switch (wave) {
    case 'square':
      return p < 0.5 ? 1 : -1;
    case 'saw':
    case 'sawtooth':
      return 2 * p - 1;
    case 'triangle':
      return 1 - 4 * Math.abs(Math.round(p - 0.25) - (p - 0.25));
    case 'noise':
      return rng() * 2 - 1;
    case 'sine':
    default:
      return Math.sin(p * Math.PI * 2);
  }
}

export function envelopeAt(t, dur, env = {}) {
  const a = Math.max(0, env.a ?? 0.01);
  const d = Math.max(0, env.d ?? 0.05);
  const s = clamp(env.s ?? 0.6, 0, 1);
  const r = Math.max(0, env.r ?? 0.05);
  if (t < 0 || t > dur) return 0;
  if (t < a) return a === 0 ? 1 : t / a;
  const t2 = t - a;
  if (t2 < d) return 1 - (1 - s) * (d === 0 ? 1 : t2 / d);
  const relStart = Math.max(0, dur - r);
  if (t >= relStart) {
    if (r === 0) return 0;
    return s * (1 - (t - relStart) / r);
  }
  return s;
}

export function renderToneEvent(event, defaults, sampleRate) {
  const tone = { ...(defaults || {}), ...(event || {}) };
  const freq = noteToFreq(event.note ?? tone.note ?? 440);
  const freqEnd = event.slideTo != null ? noteToFreq(event.slideTo) : (tone.slideTo != null ? noteToFreq(tone.slideTo) : freq);
  const dur = Math.max(0, Number(event.dur ?? tone.dur ?? 0.2));
  const total = Math.max(1, Math.floor(dur * sampleRate));
  const out = new Float32Array(total);
  let phase = 0;
  const vol = clamp(Number(tone.vol ?? 0.5), 0, 1);
  const wave = tone.wave || 'square';
  for (let i = 0; i < total; i++) {
    const t = i / sampleRate;
    const k = total <= 1 ? 0 : i / (total - 1);
    const f = freq + (freqEnd - freq) * k;
    phase += f / sampleRate;
    out[i] = oscSample(wave, phase) * envelopeAt(t, dur, tone.env) * vol;
  }
  return out;
}

export function mixInto(target, source, offsetSamples = 0, gain = 1) {
  for (let i = 0; i < source.length; i++) {
    const j = offsetSamples + i;
    if (j < 0) continue;
    if (j >= target.length) break;
    target[j] += source[i] * gain;
  }
}

export function normalize(samples, target = 0.9) {
  let peak = 0;
  for (let i = 0; i < samples.length; i++) peak = Math.max(peak, Math.abs(samples[i]));
  if (peak === 0 || peak <= target) return samples;
  const k = target / peak;
  for (let i = 0; i < samples.length; i++) samples[i] *= k;
  return samples;
}
