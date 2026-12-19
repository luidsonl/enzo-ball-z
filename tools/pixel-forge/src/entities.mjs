// Entity sprite/asset facade.
// - Per-entity code defines per-state frame dimensions/anchors and entity specifics.
// - Humanoids use matrix atlas layout: rows = states, columns = frames of each state.

import * as enzo from './entities/enzo.mjs';
import * as valentina from './entities/valentina.mjs';
import { buildSlimeAssets, validateSlimeAssets } from './entities/slime.mjs';
import { buildBetabotAssets, validateBetabotAssets } from './entities/betabot.mjs';
import {
  HUMANOID_CLIPS,
  HUMANOID_FALLBACKS,
  HUMANOID_FRAMES,
  HUMANOID_STATE_ORDER,
  buildHumanoidEntity,
  computeMatrixLayout,
  validateHumanoidEntity,
} from './entities/humanoid.mjs';
import { createStats, loadCache, saveCache } from './cache.mjs';

export { HUMANOID_CLIPS, HUMANOID_FALLBACKS, HUMANOID_FRAMES, HUMANOID_STATE_ORDER, computeMatrixLayout };

export function computeHumanoidMatrixLayout(entity = enzo) {
  return computeMatrixLayout(entity);
}

const HUMANOID_ENTITIES = [enzo, valentina];

export function buildEntityAssets(opts = {}) {
  const force = opts.force ?? false;
  const stats = opts.stats ?? createStats();
  const cache = opts.cache ?? loadCache();
  const files = [];
  for (const entity of HUMANOID_ENTITIES) {
    files.push(...buildHumanoidEntity(entity, { force, stats, cache }));
  }
  files.push(...buildSlimeAssets({ force, stats, cache }));
  files.push(...buildBetabotAssets({ force, stats, cache }));
  if (!opts.cache) saveCache(cache);
  return files;
}

export function validateEntityAssets() {
  const errors = [];
  for (const entity of HUMANOID_ENTITIES) {
    validateHumanoidEntity(entity, errors);
  }
  validateSlimeAssets(errors);
  validateBetabotAssets(errors);
  return errors;
}
