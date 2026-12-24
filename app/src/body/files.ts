// The body's files, as the build ships them: gzip packs, or JSON for hosts that only serve web
// file types (`npm run build:text`). The rest of the app sees the same bytes either way.
const TEXT = import.meta.env.MODE === 'text'

/** Where the build keeps a file */
export const address = (url: string) => (TEXT ? url.replace(/bin$/, 'json') : url)

/** The bytes of a file. `got` is the answer when it was already asked for. */
export async function read(url: string, got?: Response, init?: RequestInit): Promise<Uint8Array<ArrayBuffer>> {
  const res = got ?? await fetch(address(url), init)
  if (!res.ok || !res.body) throw new Error(`Could not load ${url} (${res.status})`)
  return new Uint8Array(await (TEXT ? res : new Response(res.body.pipeThrough(new DecompressionStream('gzip')))).arrayBuffer())
}

/** A pack of geometry */
export async function readPack(url: string, got?: Response): Promise<Uint8Array<ArrayBuffer>> {
  const bytes = await read(url, got)
  return TEXT ? fromBase64((JSON.parse(new TextDecoder().decode(bytes)) as { data: string }).data) : bytes
}

function fromBase64(text: string): Uint8Array<ArrayBuffer> {
  const quick = Uint8Array as unknown as { fromBase64?(s: string): Uint8Array<ArrayBuffer> }
  if (quick.fromBase64) return quick.fromBase64(text)
  const chars = atob(text)
  const out = new Uint8Array(chars.length)
  for (let i = 0; i < chars.length; i++) out[i] = chars.charCodeAt(i)
  return out
}
