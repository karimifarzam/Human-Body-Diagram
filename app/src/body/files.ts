// The body's files, as the build ships them: gzip packs, or JSON for hosts that only serve web
// file types (`npm run build:text`). The rest of the app sees the same bytes either way.
export const TEXT = import.meta.env.MODE === 'text'

export async function read(url: string, onBytes?: (n: number) => void, init?: RequestInit): Promise<Uint8Array<ArrayBuffer>> {
  const res = await fetch(TEXT ? url.replace(/bin$/, 'json') : url, init)
  if (!res.ok || !res.body) throw new Error(`Could not load ${url} (${res.status})`)
  const counted = res.body.pipeThrough(
    new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
      transform(chunk, out) {
        onBytes?.(chunk.byteLength)
        out.enqueue(chunk)
      },
    }),
  )
  return new Uint8Array(await new Response(TEXT ? counted : counted.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer())
}

/** A pack of geometry. `size` is its length as a gzip pack, which `onBytes` counts in. */
export async function readPack(url: string, raw: number, size: number, onBytes?: (n: number) => void): Promise<Uint8Array<ArrayBuffer>> {
  if (!TEXT) return read(url, onBytes)
  const share = size / ((raw * 4) / 3)
  const text = new TextDecoder().decode(await read(url, onBytes && ((n) => onBytes(n * share))))
  return fromBase64((JSON.parse(text) as { data: string }).data)
}

function fromBase64(text: string): Uint8Array<ArrayBuffer> {
  const quick = Uint8Array as unknown as { fromBase64?(s: string): Uint8Array<ArrayBuffer> }
  if (quick.fromBase64) return quick.fromBase64(text)
  const chars = atob(text)
  const out = new Uint8Array(chars.length)
  for (let i = 0; i < chars.length; i++) out[i] = chars.charCodeAt(i)
  return out
}
