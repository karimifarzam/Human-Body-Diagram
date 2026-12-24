// Geometry packs are gzip around meshoptimizer streams. Unpacked here, usually off the main thread.
import { MeshoptDecoder } from 'meshoptimizer/decoder'

export interface PackSpec {
  url: string
  /** compressed stream lengths, in order */
  sizes: number[]
  /** element count and byte stride of each stream; stride 0 marks an index stream */
  streams: [count: number, stride: number][]
}

export async function unpack(spec: PackSpec, onBytes?: (n: number) => void): Promise<Uint8Array<ArrayBuffer>> {
  const res = await fetch(spec.url)
  if (!res.ok || !res.body) throw new Error(`Could not load ${spec.url} (${res.status})`)
  const counted = res.body.pipeThrough(
    new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
      transform(chunk, out) {
        onBytes?.(chunk.byteLength)
        out.enqueue(chunk)
      },
    }),
  )
  const raw = new Uint8Array(await new Response(counted.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer())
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
