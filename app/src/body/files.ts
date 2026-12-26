// The body's files, as the build ships them: gzip packs, or JSON for hosts that only serve web
// file types (`npm run build:text`). The rest of the app sees the same bytes either way.
import { missing, patiently } from '../again.ts'

const TEXT = import.meta.env.MODE === 'text'

/** Marks of the content of files whose names stay the same from version to version. Filled in by vite.config.ts. */
declare const STAMPS: Record<string, string>

/** Where the build keeps a file */
export const address = (url: string) => (TEXT ? url.replace(/bin$/, 'json') : url)
/** Address of a file of public/ whose name stays the same, and how to ask for it */
export const fixed = (name: string): [url: string, how: RequestInit] =>
  [`${import.meta.env.BASE_URL}${address(name)}${STAMPS[name] ?? ''}`, STAMPS[name] ? {} : { cache: 'no-cache' }]

/** The bytes of a file. `got` is the answer when it was already asked for. */
export async function read(url: string, got?: Response, how?: RequestInit): Promise<Uint8Array<ArrayBuffer>> {
  return patiently(async (round) => {
    // What came only in part may have been kept that way
    const res = (!round && got) || await fetch(url, round ? { ...how, cache: 'reload' } : how)
    if (res.status === 404 || res.status === 410) throw missing(url)
    if (!res.ok || !res.body) throw new Error(`Could not load ${url} (${res.status})`)
    return new Uint8Array(await (TEXT ? res : new Response(res.body.pipeThrough(new DecompressionStream('gzip')))).arrayBuffer())
  })
}

/** A pack of geometry */
export async function readPack(url: string, got?: Response): Promise<Uint8Array<ArrayBuffer>> {
  const bytes = await read(address(url), got)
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
