import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import { mapForgeApiPlugin } from './src/vite_api_plugin.mjs';

const rootDir = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  root: rootDir,
  base: './',
  plugins: [mapForgeApiPlugin()],
  server: {
    port: 5175,
    strictPort: false,
    fs: {
      allow: [rootDir],
    },
  },
});
