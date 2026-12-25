import { readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { brotliCompressSync, constants, gunzipSync } from 'node:zlib'
import react from '@vitejs/plugin-react'
import { defineConfig, transformWithOxc, type Plugin } from 'vite'
import type { Kind, Plan } from './src/early.ts'

// `npm run build:text`: some hosts, claude.ai among them, only serve web file types and refuse the
// .bin packs. This writes the same bytes as JSON, which such hosts compress on the way out.
const INDEX = ['atlas.bin', 'content.bin', 'about.bin']

function asText(name: string, packed: Buffer): string | Buffer {
  const bytes = gunzipSync(packed)
  const what = `Part of the 3D body. The bytes of ${name} once unzipped, in base64: meshoptimizer streams, laid out as atlas.json says.`
  return INDEX.includes(name) ? bytes : JSON.stringify({ what, data: bytes.toString('base64') })
}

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
        await writeFile(join(dir, name.replace(/bin$/, 'json')), asText(name, await readFile(join(dir, name))))
        await rm(join(dir, name))
      }
    },
  }
}

/** Puts src/early.ts into the page, with the files the first picture needs. */
function earlyStart(): Plugin {
  let root = '', base = '', text = false
  return {
    name: 'early-start',
    configResolved(config) {
      root = config.root
      base = config.base
      text = config.command === 'build' && config.mode === 'text'
    },
    transformIndexHtml: {
      order: 'post',
      async handler(html, { bundle }) {
        const atlas = join(root, 'public/atlas')
        const file = async (name: string, fresh?: boolean): Promise<Plan['files'][number]> => {
          const packed = await readFile(join(atlas, name))
          const url = `${base}atlas/${text ? name.replace(/bin$/, 'json') : name}`
          return [url, Buffer.byteLength(text ? asText(name, packed) : packed), ...(fresh ? [true] : []) as [true?]]
        }
        const man = JSON.parse(gunzipSync(await readFile(join(atlas, 'atlas.bin'))).toString()) as { systems: { key: string; levels: { file: string }[] }[] }
        const simplest = (...keys: string[]) => Promise.all(keys.map((k) => file(man.systems.find((s) => s.key === k)!.levels[0].file)))
        const engine = async (kind: Kind) => {
          const [code, wasm] = ['engine.js', 'engine_bg.wasm'].map((f) => `src/engine/${kind}/${f}`)
          const program = await readFile(join(root, wasm))
          const out = Object.values(bundle ?? {})
          const built = [out.find((x) => x.type === 'chunk' && x.facadeModuleId === join(root, code)), out.find((x) => x.type === 'asset' && x.originalFileNames.includes(wasm))]
          if (bundle && !built.every(Boolean)) throw new Error(`The ${kind} renderer is not in the bundle`)
          return {
            code: base + (built[0]?.fileName ?? code), url: base + (built[1]?.fileName ?? wasm), size: program.length,
            sent: brotliCompressSync(program, { params: { [constants.BROTLI_PARAM_QUALITY]: 5 } }).length,
          }
        }
        const plan: Plan = { files: [await file('atlas.bin', true), await file('content.bin', true), ...await simplest('bone', 'joint')], next: (await simplest('muscle')).map(([url]) => url), engine: { webgpu: await engine('webgpu'), webgl: await engine('webgl') } }
        const { code } = await transformWithOxc(await readFile(join(root, 'src/early.ts'), 'utf8'), 'early.ts')
        return html.replace('<!-- src/early.ts -->', () => `<script>\n{\nconst PLAN = ${JSON.stringify(plan)}\n${code.replace(/^export .*$/gm, '').replace(/^\/\/.*$/gm, '').trim()}\n}\n</script>`)
      },
    },
  }
}

export default defineConfig({
  base: './',
  plugins: [react(), earlyStart(), atlasAsText()],
  worker: { format: 'es' },
  build: { target: 'es2022', assetsInlineLimit: 0, chunkSizeWarningLimit: 900 },
  server: { fs: { strict: false } },
})
