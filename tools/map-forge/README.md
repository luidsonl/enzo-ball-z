# map-forge

Vite + Node tool for creating and editing EnzoBallZ maps.

It runs separately from the game and edits source files directly:

- `assets/levels/*.txt` (stage maps)
- `assets/overworld/world1.txt` (overworld map)
- `crates/enzo-core/src/levels.rs` (embedded level registry for game engine/debug)

## Run (UI)

```bash
npm run map:dev
```

Then open the local Vite URL (default: `http://localhost:5175`).

The UI can:
- list/create/load levels
- paint blocks/enemies/items/markers with a palette
- edit level metadata (name/world/background/music/stage)
- normalize legend/symbols automatically
- edit overworld map text/grid and add stage defs
- **save changes directly to source files**

## CLI

```bash
node tools/map-forge/cli.mjs palette
node tools/map-forge/cli.mjs levels list
node tools/map-forge/cli.mjs levels sync

node tools/map-forge/cli.mjs level inspect 1x1
node tools/map-forge/cli.mjs level create 1x9 --name "New Stage" --world green_hills --background hills_day --music stage_theme --width 60 --height 18 --ground 2
node tools/map-forge/cli.mjs level normalize 1x9
node tools/map-forge/cli.mjs level set 1x9 --row 10 --col 5 --ch S

node tools/map-forge/cli.mjs overworld inspect
node tools/map-forge/cli.mjs overworld set --row 2 --col 10 --ch t
node tools/map-forge/cli.mjs overworld add-stage --symbol 9 --id 1x9 --level assets/levels/1x9.txt --name 9 --base grass --path path
```

## Notes

- `level create` auto-generates legend/symbols and syncs `levels.rs`.
- Saving from the UI also normalizes legend and syncs `levels.rs`.
- Use debug/sandbox mode in-game (Levels tab) to load and test registered levels quickly.
