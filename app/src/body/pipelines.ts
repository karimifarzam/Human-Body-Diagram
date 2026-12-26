// The renderer can only have the browser build a pipeline on the spot. That takes long on a phone, and holds up
// the page or the picture meanwhile. This has it built beside the page instead.

interface Device {
  createRenderPipeline(what: unknown): unknown
  createRenderPipelineAsync(what: unknown): Promise<unknown>
}

/** `ask` makes the renderer ask the browser for one pipeline. The first time it is only to learn what it wants,
 *  the second time it gets what was made. Nothing for a browser that cannot do this. */
export function aside(): ((ask: () => void) => Promise<void>) | undefined {
  const device = (globalThis as { GPUDevice?: { prototype: Device } }).GPUDevice?.prototype
  if (!device?.createRenderPipelineAsync) return
  const own = device.createRenderPipeline
  const meet = (ask: () => void, answer: (this: Device, what: unknown) => unknown) => {
    device.createRenderPipeline = answer
    try {
      ask()
    } finally {
      device.createRenderPipeline = own
    }
  }
  return async (ask) => {
    let job: Promise<unknown> | undefined
    meet(ask, function (what) {
      job = this.createRenderPipelineAsync(what)
      return {}
    })
    const made = await job
    meet(ask, () => made)
  }
}
