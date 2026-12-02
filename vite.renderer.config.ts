import { cpSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { classicEmberSupport, ember, extensions } from '@embroider/vite';
import { babel } from '@rollup/plugin-babel';
import svgJar from '@svg-jar/plugin/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig, type Plugin } from 'vite';
import viteTestemElectron from 'vite-plugin-testem-electron';

const magnifierDir = fileURLToPath(
  new URL('./node_modules/hue-hunter/.vite/renderer', import.meta.url)
);

/**
 * Serves hue-hunter's prebuilt magnifier page at /magnifier/, where the Tauri
 * app's color picker window loads it.
 */
function magnifier(): Plugin {
  let outDir = 'dist';

  return {
    name: 'swach:magnifier',
    configResolved(config) {
      outDir = config.build.outDir;
    },
    configureServer(server) {
      server.middlewares.use('/magnifier', (req, res, next) => {
        const path = req.url === '/' ? '/index.html' : (req.url ?? '/');
        req.url = `/@fs${join(magnifierDir, path)}`;
        next();
      });
    },
    writeBundle() {
      cpSync(magnifierDir, join(outDir, 'magnifier'), { recursive: true });
    },
  };
}

export default defineConfig({
  plugins: [
    classicEmberSupport(),
    ember(),
    svgJar({ target: 'ember' }),
    tailwindcss(),
    viteTestemElectron(),
    magnifier(),
    // extra plugins here
    babel({
      babelHelpers: 'runtime',
      extensions,
    }),
  ],
  resolve: {
    preserveSymlinks: false,
  },
});
