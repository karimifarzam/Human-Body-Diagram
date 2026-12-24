import { unpack, type PackSpec } from './unpack.ts'

declare const self: DedicatedWorkerGlobalScope

self.onmessage = async (e: MessageEvent<{ id: number; spec: PackSpec; got?: ArrayBuffer }>) => {
  const { id, spec, got } = e.data
  try {
    const out = await unpack(spec, got)
    self.postMessage({ id, out }, [out.buffer])
  } catch (err) {
    self.postMessage({ id, error: String(err) })
  }
}
