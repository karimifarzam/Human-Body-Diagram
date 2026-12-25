// Packs the command-line tool, and writes what assistants read, into public/ beside the body:
//   human-body.tgz and human-body-<mark>.tgz   the tool, to be run with npx
//   agents.md                                  how to show a report, with or without the tool
//   names/*.txt                                all names, for assistants that cannot run commands
import { createHash } from 'node:crypto'
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { build, type Rollup } from 'vite'
import { openBodies } from './data.ts'
import { guide, SITE, skill, text } from './guide.ts'
import { LISTS, sayList } from './say.ts'

const app = join(import.meta.dirname, '..'), pub = join(app, 'public'), atlasDir = join(pub, 'atlas')
const bodies = openBodies(atlasDir), { man } = bodies.male.atlas

/** A tar archive that is the same for the same files */
function tar(files: [name: string, data: Buffer][]): Buffer {
  const out: Buffer[] = []
  for (const [name, data] of files) {
    const head = Buffer.alloc(512)
    const put = (s: string, at: number) => head.write(s, at, 'latin1')
    const octal = (n: number, size: number) => n.toString(8).padStart(size - 1, '0') + '\0'
    put(`package/${name}`, 0)
    put(octal(name.endsWith('.mjs') ? 0o755 : 0o644, 8), 100)
    put(octal(0, 8), 108)
    put(octal(0, 8), 116)
    put(octal(data.length, 12), 124)
    put(octal(499162500, 12), 136)
    put('        ', 148)
    put('0', 156)
    put('ustar\x0000', 257)
    put(octal(head.reduce((a, b) => a + b, 0), 7) + ' ', 148)
    out.push(head, data, Buffer.alloc((512 - (data.length % 512)) % 512))
  }
  return Buffer.concat([...out, Buffer.alloc(1024)])
}

// One file to read, not minified: people should be able to see what a program does with their reports
const { output: [chunk] } = (await build({
  configFile: false, logLevel: 'warn', publicDir: false, ssr: { noExternal: true },
  build: { ssr: join(import.meta.dirname, 'cli.ts'), target: 'node18', write: false, minify: false },
})) as Rollup.RollupOutput
const packs = ['atlas.bin', 'content.bin', 'about.bin', 'near.bin', man.lines.file, man.shape.file].map((f): [string, Buffer] => [`data/${f}`, readFileSync(join(atlasDir, f))])
const files: [string, Buffer][] = [
  ['human-body.mjs', Buffer.from(chunk.code)],
  ['GUIDE.md', Buffer.from(guide('tool', bodies, '', true))], ['AGENTS.md', Buffer.from(guide('agent', bodies))], ['SKILL.md', Buffer.from(skill(bodies))], ['NOTICE.txt', Buffer.from(text('notice.txt').replaceAll('{SITE}', SITE))], ...packs,
]
const mark = createHash('sha256').update(tar(files)).digest('hex').slice(0, 8)
files.unshift(['package.json', Buffer.from(JSON.stringify({
  name: 'human-body', version: `1.0.0-${mark}`, description: 'See a medical report on a 3D body', type: 'module', bin: { 'human-body': 'human-body.mjs' }, engines: { node: '>=18.7' }, homepage: SITE, license: 'SEE LICENSE IN NOTICE.txt', private: true,
}, null, 2))])

for (const f of readdirSync(pub)) if (/^(human-body.*\.tgz|agents\.md|names)$/.test(f)) rmSync(join(pub, f), { recursive: true })
const tgz = gzipSync(tar(files), { level: 9 })
writeFileSync(join(pub, 'human-body.tgz'), tgz)
writeFileSync(join(pub, `human-body-${mark}.tgz`), tgz)
writeFileSync(join(pub, 'agents.md'), guide('link', bodies, `${SITE}human-body-${mark}.tgz`))
mkdirSync(join(pub, 'names'))
for (const [f, title, kinds] of LISTS) writeFileSync(join(pub, `names/${f}.txt`), `${title} that the 3D body at ${SITE} knows by name.\n[left, right]: there is one on each side. [female body], [male body]: only that one has it. Behind the colon: other names that work too.\n\n${sayList(kinds, bodies)}\n`)
console.log(`human-body-${mark}.tgz, ${Math.round(tgz.length / 1000)} kB, of which the program is ${Math.round(chunk.code.length / 1000)} kB unpacked`)
