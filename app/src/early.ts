// Runs before the app itself has arrived: draws the loading bar, and already asks for the files the first
// picture needs, so that the bar has something true to show from the first moment. vite.config.ts writes
// this into index.html and fills in PLAN. Only types may be imported here; the app's side is start.ts.

export type Kind = 'webgpu' | 'webgl'

export interface Plan {
  /** address, size in bytes once it is out of any transfer compression, and how to ask for it */
  files: [url: string, size: number, how: RequestInit][]
  /** what the woman's body needs besides, before the first picture */
  hers: Plan['files']
  /** files to ask for as soon as all of these are there */
  next: string[]
  /** the renderer: its code and its program, with the size of the program and what is sent of it */
  engine: Record<Kind, { code: string; url: string; size: number; sent: number }>
}

export interface Early {
  /** which renderer this browser can run */
  kind: Promise<Kind>
  /** the body to begin with: the one that the address names, or that the person chose last time */
  body: 'male' | 'female'
  /** a file that was asked for here, by its address, or the program of a renderer, by its kind. Only once. */
  take(name: string): Promise<Response> | undefined
  /** note how far a job has come, 0 to 1; or, with `ms`, how far it should be after a wait that cannot be measured */
  mark(job: string, share: number, ms?: number): void
  /** ask for a renderer */
  engine(kind: Kind): void
  /** start over, for another picture after one that was lost */
  again(kind: Kind): void
  /** the picture is there */
  end(): void
  /** there will be no picture */
  stop(): void
}

declare const PLAN: Plan

const box = document.querySelector<HTMLElement>('.loading')!
const bar = box.firstElementChild as HTMLElement

let chosen = false
try {
  const saved = JSON.parse(localStorage.getItem('human-body')!)
  if (saved.theme === 'light') document.documentElement.dataset.look = 'light'
  chosen = saved.body === 'female'
} catch { /* nothing saved, or not allowed to look */ }
const named = /^#(?:(female)\b|case\?(?:.*&)?body=(fe)?male\b)/.exec(location.hash)
const her = named ? !!(named[1] ?? named[2]) : chosen

/** Weight and share done. Weights are bytes; work that is not a download weighs as much as the bytes that take as long. */
let jobs: Record<string, [number, number]> = {}
let shown = 0

const mark = (job: string, share: number, ms = 350) => {
  if (!jobs[job]) return
  jobs[job][1] = Math.max(jobs[job][1], Math.min(1, share))
  const all = Object.values(jobs)
  const now = all.reduce((n, [w, s]) => n + w * s, 0) / all.reduce((n, [w]) => n + w, 0)
  // The renderer joins the list a moment after the rest. The bar waits for it rather than going back.
  if (now <= shown) return
  shown = now
  pace = ms
  // Between frames the page does not know where the bar has got to, and would set off from further back
  drawing ||= requestAnimationFrame(draw)
}

let drawing = 0, pace = 0
const draw = () => {
  drawing = 0
  bar.style.transitionDuration = `${pace}ms`
  bar.style.transform = `scaleX(${shown})`
  box.setAttribute('aria-valuenow', String(Math.round(shown * 100)))
}

const waiting = new Map<string, Promise<Response>>()

const get = async (url: string, init?: RequestInit) => {
  const res = await fetch(url, init)
  if (!res.ok) throw new Error(`Could not load ${url} (${res.status})`)
  return res
}

const keep = (name: string, job: Promise<Response>) => {
  job.catch(() => {})
  waiting.set(name, job)
}

/** Settles once the whole file is there */
const ask = async (name: string, url: string, size: number, weight: number, init: RequestInit) => {
  jobs[name] = [weight, 0]
  const job = get(url, init)
  keep(name, job)
  await count((await job).clone(), name, size)
}

const count = async (res: Response, name: string, size: number) => {
  const from = res.body!.getReader()
  for (let got = 0; ; ) {
    const { done, value } = await from.read()
    if (done) return mark(name, 1)
    mark(name, (got += value.length) / size)
  }
}

const engine = (kind: Kind) => {
  const e = PLAN.engine[kind]
  document.head.append(Object.assign(document.createElement('link'), { rel: 'modulepreload', href: e.code }))
  return ask(kind, e.url, e.size, e.sent, {})
}

const begin = (kind: Promise<Kind>): Promise<Kind> => {
  jobs = { app: [2.5e5, 0], start: [9e5, 0], picture: [5e5, 0] }
  shown = 0
  waiting.clear()
  const first = Promise.allSettled([
    kind.then(engine),
    ...[...PLAN.files, ...(her ? PLAN.hers : [])].map(([url, size, how]) => ask(url, url, size, size, how)),
  ])
  for (const url of PLAN.next) keep(url, first.then(() => get(url)))
  return kind
}

const early: Early = {
  kind: begin((async () => {
    const gpu = (navigator as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu
    return !new URLSearchParams(location.search).has('gl') && gpu && (await gpu.requestAdapter().catch(() => null)) ? 'webgpu' : 'webgl'
  })()),
  body: her ? 'female' : 'male',
  take(name) {
    const job = waiting.get(name)
    waiting.delete(name)
    return job
  },
  mark,
  engine: (kind) => void engine(kind).catch(() => {}),
  again(kind) {
    bar.style.transitionDuration = '0s'
    bar.style.transform = ''
    box.hidden = false
    delete box.dataset.done
    this.kind = begin(Promise.resolve(kind))
    mark('app', 1)
  },
  end() {
    for (const job in jobs) mark(job, 1, 220)
    box.dataset.done = ''
    setTimeout(() => (box.hidden = 'done' in box.dataset), 700)
  },
  stop() {
    box.hidden = true
  },
}
Object.assign(window, { __early: early })
