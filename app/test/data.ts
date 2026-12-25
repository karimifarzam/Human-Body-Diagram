import { readFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'
import { MeshoptDecoder } from 'meshoptimizer/decoder'
import { Atlas, type Content, type Manifest } from '../src/body/atlas.ts'
import { LINES, Ways } from '../src/flow/ways.ts'

const open = (file: string) => gunzipSync(readFileSync(new URL(`../public/atlas/${file}`, import.meta.url)))
const read = <T>(name: string): T => JSON.parse(open(`${name}.bin`).toString()) as T

export const man = read<Manifest>('atlas')
export const content = read<Content>('content')
export const about = read<Record<string, { l?: string; t?: string; u?: string }>>('about')
export const atlas = new Atlas(man, content)

await MeshoptDecoder.ready
const { file, points, sizes } = man.lines, packed = open(file), lines = new Uint8Array(points * LINES.reduce((a, b) => a + b))
LINES.reduce(([from, to], size, i) => {
  MeshoptDecoder.decodeVertexBuffer(lines.subarray(to, to + size * points), points, size, packed.subarray(from, from + sizes[i]))
  return [from + sizes[i], to + size * points]
}, [0, 0])
export const ways = new Ways(lines, atlas)
