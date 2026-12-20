import { noteToFreq } from './notes.mjs';
import { mixInto, normalize, renderToneEvent } from './dsp.mjs';

export function beatsToSeconds(beats, bpm) {
  return (beats * 60) / bpm;
}

export function renderSfx(def, tones, options = {}) {
  const sampleRate = options.sampleRate ?? def.sampleRate ?? 44100;
  const events = def.events || [];
  let lengthSec = Number(def.duration || 0);
  for (const ev of events) {
    const tone = tones[ev.tone] || {};
    const end = Number(ev.t || 0) + Number(ev.dur ?? tone.dur ?? 0.2);
    if (end > lengthSec) lengthSec = end;
  }
  const out = new Float32Array(Math.max(1, Math.ceil(lengthSec * sampleRate)));
  for (const ev of events) {
    const tone = tones[ev.tone] || {};
    const samples = renderToneEvent(ev, tone, sampleRate);
    mixInto(out, samples, Math.floor(Number(ev.t || 0) * sampleRate), Number(ev.gain ?? 1));
  }
  return { sampleRate, channels: 1, samples: normalize(out, 0.9) };
}

function parseNoteToken(token) {
  // "C4" | "C4:0.5" | ["C4",0.5] | {note,beats,dur}
  if (Array.isArray(token)) return { note: token[0], beats: Number(token[1] ?? 1), vol: token[2] };
  if (typeof token === 'object' && token) return token;
  if (typeof token === 'string') {
    const [note, beats] = token.split(':');
    return { note, beats: beats == null || beats === '' ? 1 : Number(beats) };
  }
  return { note: 'REST', beats: 1 };
}

export function renderMusic(def, tones, options = {}) {
  const sampleRate = options.sampleRate ?? def.sampleRate ?? 44100;
  const bpm = Number(def.bpm ?? 120);
  const tracks = def.tracks || [];
  let lengthBeats = Number(def.lengthBeats || 0);
  for (const track of tracks) {
    let b = 0;
    for (const token of (track.pattern || [])) {
      const n = parseNoteToken(token);
      b += Number(n.beats ?? n.dur ?? 1);
    }
    if (b > lengthBeats) lengthBeats = b;
  }
  const totalSamples = Math.max(1, Math.ceil(beatsToSeconds(lengthBeats, bpm) * sampleRate));
  const out = new Float32Array(totalSamples);
  for (const track of tracks) {
    const tone = tones[track.instrument || track.tone] || {};
    let beat = 0;
    for (const token of (track.pattern || [])) {
      const n = parseNoteToken(token);
      const beats = Number(n.beats ?? n.dur ?? 1);
      const tSec = beatsToSeconds(beat, bpm);
      const durSec = beatsToSeconds(beats, bpm);
      if (n.note !== '-' && n.note !== 'REST' && n.note != null) {
        const ev = { ...n, note: n.note, dur: durSec, vol: n.vol ?? tone.vol ?? 0.4 };
        const samples = renderToneEvent(ev, tone, sampleRate);
        mixInto(out, samples, Math.floor(tSec * sampleRate), Number(track.gain ?? 1));
      }
      beat += beats;
    }
  }
  return { sampleRate, channels: 1, samples: normalize(out, 0.9), bpm, lengthBeats, loop: !!def.loop };
}
