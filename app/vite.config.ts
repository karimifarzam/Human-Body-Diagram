import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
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

/**
 * Packs of shapes have a mark of their content in their names. The index files and the figures do not, so
 * they get it behind their address: caches on the way then never mix two versions of the body.
 */
function stamps(root: string): Record<string, string> {
  const names = [...INDEX.map((f) => `atlas/${f}`), ...readdirSync(join(root, 'public/figures')).map((f) => `figures/${f}`)]
  return Object.fromEntries(names.map((f) => [f, `?v=${createHash('sha256').update(readFileSync(join(root, 'public', f))).digest('hex').slice(0, 8)}`]))
}

/** Puts src/early.ts into the page, with the files the first picture needs. */
function earlyStart(marks: Record<string, string>): Plugin {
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
        const file = async (name: string, how: RequestInit): Promise<Plan['files'][number]> => {
          const packed = await readFile(join(atlas, name))
          const url = `${base}atlas/${text ? name.replace(/bin$/, 'json') : name}${marks[`atlas/${name}`] ?? ''}`
          return [url, Buffer.byteLength(text ? asText(name, packed) : packed), how]
        }
        const man = JSON.parse(gunzipSync(await readFile(join(atlas, 'atlas.bin'))).toString()) as { systems: { key: string; levels: { file: string }[] }[]; shape: { file: string } }
        const simplest = (...keys: string[]) => Promise.all(keys.map((k) => file(man.systems.find((s) => s.key === k)!.levels[0].file, { priority: 'low' })))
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
        // The styles would hold up both the first paint and the script below: it asks for them itself
        let css: string | undefined
        html = html.replace(/\s*<link rel="stylesheet"[^>]* href="([^"]+)"[^>]*>/, (_, href: string) => ((css = href), ''))
        const worker = Object.keys(bundle ?? {}).find((f) => /unpack\.worker-[^/]*\.js$/.test(f))
        if (bundle && !(css && worker)) throw new Error('The styles or the unpacker are not in the bundle')
        const still = (name: string) => `${base}figures/${name}.webp${marks[`figures/${name}.webp`] ?? ''}`
        const index = (name: string) => file(name, marks[`atlas/${name}`] ? {} : { cache: 'no-cache' })
        const plan: Plan = { css, still: { male: still('start'), female: still('female-start') }, worker: worker && base + worker, files: [await index('atlas.bin'), await index('content.bin'), ...await simplest('bone', 'joint')], hers: [await file(man.shape.file, { priority: 'low' })], next: (await simplest('muscle')).map(([url]) => url), engine: { webgpu: await engine('webgpu'), webgl: await engine('webgl') } }
        const { code } = await transformWithOxc(await readFile(join(root, 'src/early.ts'), 'utf8'), 'early.ts')
        return html.replace('<!-- src/early.ts -->', () => `<script>\n{\nconst PLAN = ${JSON.stringify(plan)}\n${code.replace(/^export .*$/gm, '').replace(/^\/\/.*$/gm, '').trim()}\n}\n</script>`)
      },
    },
  }
}

export default defineConfig(({ mode }) => {
  const marks = mode === 'text' ? {} : stamps(import.meta.dirname)
  return {
    base: './',
    // The tool has a mark of its content in its name too, because npx never looks again at an address it knows
    define: { STAMPS: JSON.stringify(marks), TOOL: JSON.stringify(readdirSync(join(import.meta.dirname, 'public')).find((f) => /^human-body-.*\.tgz$/.test(f)) ?? 'human-body.tgz') },
    plugins: [react(), earlyStart(marks), atlasAsText()],
    worker: { format: 'es' },
    build: { target: 'es2022', assetsInlineLimit: 0, chunkSizeWarningLimit: 900 },
    server: { fs: { strict: false } },
  }
})
