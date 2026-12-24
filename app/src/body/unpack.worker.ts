import { unpack, type PackSpec } from './unpack.ts'

declare const self: DedicatedWorkerGlobalScope

self.onmessage = async (e: MessageEvent<{ id: number; spec: PackSpec }>) => {
  const { id, spec } = e.data
  try {
    const out = await unpack(spec, (bytes) => self.postMessage({ id, bytes }))
    self.postMessage({ id, out }, [out.buffer])
  } catch (err) {
    self.postMessage({ id, error: String(err) })
  }
}
