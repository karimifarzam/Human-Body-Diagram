import { early } from '../start.ts'
import { address } from './files.ts'
import type { PackSpec } from './unpack.ts'

/** The unpacker for this thread, which most browsers never need here */
const here = async (spec: PackSpec, got?: ArrayBuffer) => (await import('./unpack.ts')).unpack(spec, got)

type Job = { resolve: (b: Uint8Array<ArrayBuffer>) => void; reject: (e: Error) => void; spec: PackSpec }

/** Unpacks geometry in a worker, or on the main thread where workers are not allowed. */
export class Loader {
  private worker: Worker | null = null
  private jobs = new Map<number, Job>()
  private next = 0

  constructor() {
    try {
      // The start page has one going already
      this.worker = early.worker() ?? new Worker(new URL('./unpack.worker.ts', import.meta.url), { type: 'module' })
      this.worker.onmessage = (e: MessageEvent<{ id: number; out?: Uint8Array<ArrayBuffer>; error?: string }>) => {
        const { id, out, error } = e.data
        const job = this.jobs.get(id)
        if (!job) return
        if (out) job.resolve(out)
        else job.reject(new Error(error))
        this.jobs.delete(id)
      }
      this.worker.onerror = () => this.fallBack()
    } catch {
      this.worker = null
    }
  }

  private fallBack() {
    this.worker = null
    for (const j of this.jobs.values()) here(j.spec).then(j.resolve, j.reject)
    this.jobs.clear()
  }

  close() {
    this.worker?.terminate()
    this.jobs.clear()
  }

  private soon = new Map<string, Promise<Uint8Array<ArrayBuffer>>>()
  /** Unpack something already that will be asked for in a moment */
  ahead(spec: PackSpec) {
    const job = this.load(spec)
    job.catch(() => {})
    this.soon.set(spec.url, job)
  }

  async load(spec: PackSpec): Promise<Uint8Array<ArrayBuffer>> {
    const soon = this.soon.get(spec.url)
    if (soon) {
      this.soon.delete(spec.url)
      return soon
    }
    const full = { ...spec, url: new URL(spec.url, document.baseURI).href }
    // The start page may have asked for it already. If that went wrong, ask again.
    const got = await early.take(address(spec.url))?.then((r) => r.arrayBuffer()).catch(() => undefined)
    if (!this.worker) return here(full, got)
    return new Promise((resolve, reject) => {
      const id = this.next++
      this.jobs.set(id, { resolve, reject, spec: full })
      this.worker!.postMessage({ id, spec: full, got }, got ? [got] : [])
    })
  }
}
