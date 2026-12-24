import { unpack, type PackSpec } from './unpack.ts'

type Job = { resolve: (b: Uint8Array<ArrayBuffer>) => void; reject: (e: Error) => void; onBytes?: (n: number) => void; spec: PackSpec }

/** Unpacks geometry in a worker, or on the main thread where workers are not allowed. */
export class Loader {
  private worker: Worker | null = null
  private jobs = new Map<number, Job>()
  private next = 0

  constructor() {
    try {
      this.worker = new Worker(new URL('./unpack.worker.ts', import.meta.url), { type: 'module' })
      this.worker.onmessage = (e: MessageEvent<{ id: number; bytes?: number; out?: Uint8Array<ArrayBuffer>; error?: string }>) => {
        const { id, bytes, out, error } = e.data
        const job = this.jobs.get(id)
        if (!job) return
        if (bytes) job.onBytes?.(bytes)
        if (out) job.resolve(out)
        if (error) job.reject(new Error(error))
        if (out || error) this.jobs.delete(id)
      }
      this.worker.onerror = () => this.fallBack()
    } catch {
      this.worker = null
    }
  }

  private fallBack() {
    this.worker = null
    for (const j of this.jobs.values()) unpack(j.spec, j.onBytes).then(j.resolve, j.reject)
    this.jobs.clear()
  }

  close() {
    this.worker?.terminate()
    this.jobs.clear()
  }

  load(spec: PackSpec, onBytes?: (n: number) => void): Promise<Uint8Array<ArrayBuffer>> {
    const full = { ...spec, url: new URL(spec.url, document.baseURI).href }
    if (!this.worker) return unpack(full, onBytes)
    return new Promise((resolve, reject) => {
      const id = this.next++
      this.jobs.set(id, { resolve, reject, onBytes, spec: full })
      this.worker!.postMessage({ id, spec: full })
    })
  }
}
