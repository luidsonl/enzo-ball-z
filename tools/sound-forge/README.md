# sound-forge

Project-local framework for generating **tones, sound effects, and music** from code (array-based), similar to `pixel-forge`.

## Model

- **Tone**: base synth/instrument settings (wave, envelope, volume).
- **SFX**: array/timeline of tone events (`t`, `note`, `dur`, `slideTo`, ...).
- **Music**: BPM + tracks + note arrays/patterns (`[note, beats]`), with loop metadata.

## Commands

```bash
node tools/sound-forge/cli.mjs validate
node tools/sound-forge/cli.mjs build
node tools/sound-forge/cli.mjs list
```

## Outputs

- `assets/audio/generated/sfx/*.wav`
- `assets/audio/generated/music/*.wav`
- `assets/audio/manifest.json`

## Authoring

- Tones: `tools/sound-forge/src/tones.mjs`
- SFX: `tools/sound-forge/src/sfx.mjs`
- Music: `tools/sound-forge/src/music.mjs`

Definitions are arrays/data in code; rendering is deterministic (Node builtins only).
