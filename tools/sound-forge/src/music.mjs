export const music = {
  // Music is BPM + tracks + note arrays (note:beats). Use '-' or 'REST' for silence.
  menu_theme: {
    bpm: 140,
    loop: true,
    lengthBeats: 16,
    tracks: [
      {
        instrument: 'lead',
        gain: 0.8,
        pattern: [
          ['C5',1],['E5',1],['G5',1],['E5',1],
          ['A4',1],['C5',1],['E5',1],['C5',1],
          ['F4',1],['A4',1],['C5',1],['A4',1],
          ['G4',1],['B4',1],['D5',1],['G4',1],
        ],
      },
      {
        instrument: 'bass',
        gain: 0.9,
        pattern: [
          ['C3',2],['C3',2],['A2',2],['A2',2],['F2',2],['F2',2],['G2',2],['G2',2],
        ],
      },
    ],
  },
  overworld_theme: {
    bpm: 120,
    loop: true,
    lengthBeats: 16,
    tracks: [
      { instrument: 'lead', gain: 0.75, pattern: [
        ['E4',1],['G4',1],['A4',2],['G4',1],['E4',1],['D4',2],
        ['C4',1],['D4',1],['E4',2],['D4',1],['C4',1],['C4',2],
      ]},
      { instrument: 'bass', gain: 0.8, pattern: [
        ['C3',2],['A2',2],['F2',2],['G2',2],['C3',2],['A2',2],['F2',2],['G2',2],
      ]},
    ],
  },
  stage_theme: {
    bpm: 132,
    loop: true,
    lengthBeats: 16,
    tracks: [
      { instrument: 'lead', gain: 0.75, pattern: [
        ['C5',0.5],['D5',0.5],['E5',1],['G5',1],['E5',1],
        ['A4',0.5],['C5',0.5],['D5',1],['E5',1],['C5',1],
        ['D5',0.5],['E5',0.5],['F5',1],['E5',1],['D5',1],
        ['C5',2],['G4',2],
      ]},
      { instrument: 'bass', gain: 0.85, pattern: [
        ['C3',1],['C3',1],['G2',1],['G2',1],['A2',1],['A2',1],['E2',1],['E2',1],
        ['F2',1],['F2',1],['C3',1],['C3',1],['G2',1],['G2',1],['G2',1],['G2',1],
      ]},
    ],
  },
};
