import { noteToFreq } from './notes.mjs';

export function validateAll({ tones, sfx, music }) {
  const errors = [];
  for (const [id, t] of Object.entries(tones || {})) {
    if (!t.wave) errors.push(`tone ${id}: missing wave`);
    if (t.vol != null && (t.vol < 0 || t.vol > 1)) errors.push(`tone ${id}: vol out of range`);
  }
  for (const [id, def] of Object.entries(sfx || {})) {
    if (!Array.isArray(def.events)) errors.push(`sfx ${id}: events must be array`);
    for (const [i, ev] of (def.events || []).entries()) {
      if (!ev.tone || !tones[ev.tone]) errors.push(`sfx ${id}[${i}]: unknown tone ${ev.tone}`);
      try { noteToFreq(ev.note ?? 440); } catch (e) { errors.push(`sfx ${id}[${i}]: ${e.message}`); }
      if ((ev.dur ?? 0) < 0) errors.push(`sfx ${id}[${i}]: negative duration`);
      if ((ev.t ?? 0) < 0) errors.push(`sfx ${id}[${i}]: negative time`);
    }
  }
  for (const [id, def] of Object.entries(music || {})) {
    if (!Array.isArray(def.tracks) || def.tracks.length === 0) errors.push(`music ${id}: tracks required`);
    if ((def.bpm ?? 120) <= 0) errors.push(`music ${id}: bpm must be > 0`);
    for (const [ti, track] of (def.tracks || []).entries()) {
      const toneId = track.instrument || track.tone;
      if (!toneId || !tones[toneId]) errors.push(`music ${id}.tracks[${ti}]: unknown instrument ${toneId}`);
      for (const [ni, token] of (track.pattern || []).entries()) {
        const n = Array.isArray(token) ? { note: token[0], beats: token[1] ?? 1 } : (typeof token === 'object' ? token : { note: String(token).split(':')[0], beats: Number(String(token).split(':')[1] ?? 1) });
        try { noteToFreq(n.note); } catch (e) { errors.push(`music ${id}.tracks[${ti}].pattern[${ni}]: ${e.message}`); }
        if ((n.beats ?? n.dur ?? 1) < 0) errors.push(`music ${id}.tracks[${ti}].pattern[${ni}]: negative beats`);
      }
    }
  }
  return errors;
}
