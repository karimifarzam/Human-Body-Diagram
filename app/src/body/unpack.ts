// The model's files are meshoptimizer streams, one after another. Unpacked here, usually off the main thread.
// `crates/bake` writes them, and `crates/engine/src/pack.rs` reads them for the native tools.
import { MeshoptDecoder } from 'meshoptimizer/decoder'
import { readPack } from './files.ts'

export interface PackSpec {
  url: string
  /** compressed stream lengths, in order */
  sizes: number[]
  /** how many entries the streams have, and the bytes an entry takes in each */
  count: number
  strides: number[]
  /** for geometry: how many corners its triangles have, how many vertices they use that came with coarser
   * levels, and how many vertices those levels have */
  corners?: { count: number; old: number; base: number }
}

/** `got` is the file itself, when it has arrived already */
export async function unpack(spec: PackSpec, got?: ArrayBuffer): Promise<Uint8Array<ArrayBuffer>> {
  const { count, strides, sizes, corners } = spec
  const raw = await readPack(spec.url, got && new Response(got))
  await MeshoptDecoder.ready
  const plain = strides.reduce((n, s) => n + s * count, 0)
  const out = new Uint8Array(plain + (corners ? corners.count * 4 : 0))
  let from = 0, to = 0
  const next = (i: number) => raw.subarray(from, (from += sizes[i]))
  strides.forEach((s, i) => MeshoptDecoder.decodeVertexBuffer(out.subarray(to, (to += s * count)), count, s, next(i)))
  if (!corners) return out

  // Normals are stored in fewer steps than the graphics chip reads them in, and so are the shades
  const surface = new Int16Array(out.buffer, 16 * count, 4 * count), scale = 32767 / (corners.base ? 2047 : 511)
  for (let i = 0; i < surface.length; i += 4) {
    surface[i] = Math.round(surface[i] * scale) - 32767
    surface[i + 1] = Math.round(surface[i + 1] * scale) - 32767
  }
  const shade = new Uint32Array(out.buffer, 24 * count, count)
  for (let i = 0; i < count; i++) shade[i] = (shade[i] << 2) | ((shade[i] >>> 4) & 0x03030303)

  // Corners are numbered by first use; each is either the next new vertex or the next on the list of older ones
  const index = new Uint32Array(out.buffer, plain, corners.count)
  MeshoptDecoder.decodeIndexBuffer(out.subarray(plain), corners.count, 4, next(4))
  if (corners.old) {
    const old = new Uint32Array(corners.old)
    MeshoptDecoder.decodeIndexSequence(new Uint8Array(old.buffer), corners.old, 4, next(5))
    const fresh = next(6), vertex = new Uint32Array(count + corners.old)
    for (let i = 0, o = 0, n = corners.base; i < vertex.length; i++) vertex[i] = (fresh[i >> 3] >> (i & 7)) & 1 ? n++ : old[o++]
    for (let i = 0; i < index.length; i++) index[i] = vertex[index[i]]
  }
  return out
}
