#!/usr/bin/env node
import { buildAll } from './src/build.mjs';
import { tones } from './src/tones.mjs';
import { sfx } from './src/sfx.mjs';
import { music } from './src/music.mjs';
import { validateAll } from './src/validate.mjs';

const [, , cmd = 'help', ...args] = process.argv;
const force = args.includes('--force');

if (cmd === 'build') {
  buildAll({ force });
} else if (cmd === 'validate') {
  const errors = validateAll({ tones, sfx, music });
  if (errors.length) {
    console.error(errors.join('\n'));
    process.exit(1);
  }
  console.log('sound-forge: ok');
} else if (cmd === 'list') {
  console.log(JSON.stringify({ tones: Object.keys(tones), sfx: Object.keys(sfx), music: Object.keys(music) }, null, 2));
} else {
  console.log(`sound-forge commands:
  node tools/sound-forge/cli.mjs build [--force]
  node tools/sound-forge/cli.mjs validate
  node tools/sound-forge/cli.mjs list`);
}
