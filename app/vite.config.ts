import { readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { gunzipSync } from 'node:zlib'
import react from '@vitejs/plugin-react'
import { defineConfig, type Plugin } from 'vite'

// `npm run build:text`: some hosts, claude.ai among them, only serve web file types and refuse the
// .bin packs. This writes the same bytes as JSON, which such hosts compress on the way out.
const INDEX = ['atlas.bin', 'content.bin', 'about.bin']

function atlasAsText(): Plugin {
  let dir = ''
  return {
    name: 'atlas-as-text',
    apply: (_, { command, mode }) => command === 'build' && mode === 'text',
    configResolved(config) {
      dir = resolve(config.root, config.build.outDir, 'atlas')
    },
    async closeBundle() {
      for (const name of await readdir(dir)) {
        if (!name.endsWith('.bin')) continue
        const bytes = gunzipSync(await readFile(join(dir, name)))
        const what = `Part of the 3D body. The bytes of ${name} once unzipped, in base64: meshoptimizer streams, laid out as atlas.json says.`
        await writeFile(join(dir, name.replace(/bin$/, 'json')), INDEX.includes(name) ? bytes : JSON.stringify({ what, data: bytes.toString('base64') }))
        await rm(join(dir, name))
      }
    },
  }
}

export default defineConfig({
  base: './',
  plugins: [react(), atlasAsText()],
  worker: { format: 'es' },
  build: { target: 'es2022', assetsInlineLimit: 0, chunkSizeWarningLimit: 900 },
  server: { fs: { strict: false } },
})
