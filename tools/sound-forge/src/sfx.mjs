export const sfx = {
  // SFX are arrays/timelines of tone events.
  jump: {
    duration: 0.18,
    events: [
      { t: 0, tone: 'jump', note: 'C4', dur: 0.08, slideTo: 'G5' },
      { t: 0.08, tone: 'jump', note: 'G5', dur: 0.08, slideTo: 'C5' },
    ],
  },
  coin: {
    duration: 0.22,
    events: [
      { t: 0, tone: 'coin', note: 'B5', dur: 0.06 },
      { t: 0.06, tone: 'coin', note: 'E6', dur: 0.14 },
    ],
  },
  hit: {
    duration: 0.12,
    events: [
      { t: 0, tone: 'hit', note: 220, dur: 0.12 },
      { t: 0, tone: 'jump', note: 'G3', dur: 0.04, slideTo: 'C2' },
    ],
  },
  select: {
    duration: 0.09,
    events: [
      { t: 0, tone: 'blip', note: 'C5', dur: 0.04 },
      { t: 0.04, tone: 'blip', note: 'G5', dur: 0.05 },
    ],
  },
  punch: {
    duration: 0.12,
    events: [
      { t: 0, tone: 'hit', note: 180, dur: 0.08 },
      { t: 0.01, tone: 'jump', note: 'A2', dur: 0.05, slideTo: 'D2' },
    ],
  },
  hurt: {
    duration: 0.18,
    events: [
      { t: 0, tone: 'hit', note: 160, dur: 0.1 },
      { t: 0.02, tone: 'jump', note: 'E3', dur: 0.08, slideTo: 'A2' },
    ],
  },
  death: {
    duration: 0.35,
    events: [
      { t: 0, tone: 'jump', note: 'G4', dur: 0.08, slideTo: 'D4' },
      { t: 0.08, tone: 'jump', note: 'D4', dur: 0.1, slideTo: 'G2' },
      { t: 0.18, tone: 'hit', note: 120, dur: 0.16 },
    ],
  },
  mogging: {
    duration: 0.28,
    events: [
      { t: 0, tone: 'coin', note: 'C4', dur: 0.06 },
      { t: 0.06, tone: 'coin', note: 'E4', dur: 0.06 },
      { t: 0.12, tone: 'coin', note: 'G4', dur: 0.06 },
      { t: 0.18, tone: 'coin', note: 'C5', dur: 0.1 },
    ],
  },
  nutella_shot: {
    duration: 0.2,
    events: [
      { t: 0, tone: 'jump', note: 'C5', dur: 0.05, slideTo: 'A5' },
      { t: 0.05, tone: 'jump', note: 'A5', dur: 0.12, slideTo: 'F4' },
    ],
  },
  shout: {
    duration: 0.35,
    events: [
      { t: 0, tone: 'hit', note: 260, dur: 0.25 },
      { t: 0, tone: 'jump', note: 'A3', dur: 0.18, slideTo: 'D3' },
      { t: 0.12, tone: 'jump', note: 'C4', dur: 0.18, slideTo: 'F3' },
    ],
  },
  dash: {
    duration: 0.14,
    events: [
      { t: 0, tone: 'jump', note: 'D4', dur: 0.12, slideTo: 'B5' },
    ],
  },
  aura_blast: {
    duration: 0.2,
    events: [
      { t: 0, tone: 'coin', note: 'G4', dur: 0.05 },
      { t: 0.04, tone: 'jump', note: 'D5', dur: 0.12, slideTo: 'A3' },
    ],
  },
  pickup: {
    duration: 0.18,
    events: [
      { t: 0, tone: 'coin', note: 'E5', dur: 0.05 },
      { t: 0.05, tone: 'coin', note: 'G5', dur: 0.05 },
      { t: 0.1, tone: 'coin', note: 'C6', dur: 0.08 },
    ],
  },
  heal: {
    duration: 0.28,
    events: [
      { t: 0, tone: 'coin', note: 'C5', dur: 0.06 },
      { t: 0.06, tone: 'coin', note: 'E5', dur: 0.06 },
      { t: 0.12, tone: 'coin', note: 'G5', dur: 0.08 },
      { t: 0.2, tone: 'coin', note: 'C6', dur: 0.08 },
    ],
  },
  aura_refill: {
    duration: 0.3,
    events: [
      { t: 0, tone: 'jump', note: 'A4', dur: 0.06, slideTo: 'D5' },
      { t: 0.08, tone: 'jump', note: 'D5', dur: 0.06, slideTo: 'A5' },
      { t: 0.16, tone: 'coin', note: 'E6', dur: 0.12 },
    ],
  },
  flag: {
    duration: 0.5,
    events: [
      { t: 0, tone: 'coin', note: 'C5', dur: 0.08 },
      { t: 0.08, tone: 'coin', note: 'E5', dur: 0.08 },
      { t: 0.16, tone: 'coin', note: 'G5', dur: 0.08 },
      { t: 0.24, tone: 'coin', note: 'C6', dur: 0.12 },
      { t: 0.36, tone: 'coin', note: 'E6', dur: 0.14 },
    ],
  },
};
