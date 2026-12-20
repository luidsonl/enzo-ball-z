#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "sound-forge: building audio assets"
node tools/sound-forge/cli.mjs validate
node tools/sound-forge/cli.mjs build
