// Geometry packs are meshoptimizer streams, one after another. Unpacked here, usually off the main thread.
import { MeshoptDecoder } from 'meshoptimizer/decoder'
import { readPack } from './files.ts'

export interface PackSpec {
  url: string
  /** compressed stream lengths, in order */
  sizes: number[]
  /** element count and byte stride of each stream; stride 0 marks an index stream */
  streams: [count: number, stride: number][]
}

/** `got` is the file itself, when it has arrived already */
export async function unpack(spec: PackSpec, got?: ArrayBuffer): Promise<Uint8Array<ArrayBuffer>> {
  const raw = await readPack(spec.url, got && new Response(got))
  await MeshoptDecoder.ready
  const total = spec.streams.reduce((n, [count, stride]) => n + count * (stride || 4), 0)
  const out = new Uint8Array(total)
  let from = 0
  let to = 0
  spec.streams.forEach(([count, stride], i) => {
    const src = raw.subarray(from, from + spec.sizes[i])
    const dst = out.subarray(to, to + count * (stride || 4))
    if (stride) MeshoptDecoder.decodeVertexBuffer(dst, count, stride, src)
    else MeshoptDecoder.decodeIndexBuffer(dst, count, 4, src)
    from += spec.sizes[i]
    to += count * (stride || 4)
  })
  return out
}
