// Runs before the app itself has arrived: shows how loading comes along, on a still of the skeleton that
// stands where the body will, and already asks for all that the first picture needs. vite.config.ts writes
// this into index.html and fills in PLAN. Only types may be imported here; the app's side is start.ts.

export type Kind = 'webgpu' | 'webgl'

export type Engine = typeof import('./engine/webgpu/engine.js')

export interface Plan {
  /** the app's styles, which must not hold up this page, and the still of each body */
  css?: string
  still: Record<'male' | 'female', string>
  /** the code that unpacks shapes beside the page */
  worker?: string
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
  /** the app's styles have arrived, or never will */
  styled: Promise<void>
  /** a file that was asked for here, by its address. Only once. */
  take(name: string): Promise<Response> | undefined
  /** a renderer that is on its way, ready to use. Only once. */
  program(kind: Kind): Promise<Engine> | undefined
  /** the unpacker, unless it could not be started. Only once. */
  worker(): Worker | undefined
  /** note how far a job has come, 0 to 1; or, with `ms`, how far it should be after a wait that cannot be measured */
  mark(job: string, share: number, ms?: number): void
  /** ask for a renderer */
  engine(kind: Kind): void
  /** the room that the body has, in pixels from each side of the window */
  room(): { l: number; t: number; r: number; b: number }
  /** start over, for another picture after one that was lost */
  again(kind: Kind): void
  /** the picture is there */
  end(): void
  /** there will be no picture */
  stop(): void
}

declare const PLAN: Plan

const box = document.querySelector<HTMLElement>('.loading')!
const front = box.querySelector<HTMLElement>('.front')!, still = box.querySelector('img')!, number = front.querySelector('b')!

let chosen = false
try {
  const saved = JSON.parse(localStorage.getItem('human-body')!)
  if (saved.theme === 'light') document.documentElement.dataset.look = 'light'
  chosen = saved.body === 'female'
} catch { /* nothing saved, or not allowed to look */ }
const named = /^#(?:(female)\b|case\?(?:.*&)?body=(fe)?male\b)/.exec(location.hash)
const her = named ? !!(named[1] ?? named[2]) : chosen

still.fetchPriority = 'high'
still.onload = () => (box.dataset.still = '')
still.src = PLAN.still[her ? 'female' : 'male']

/** Weight and share done. Weights are bytes; work that is not a download weighs as much as the bytes that take as long. */
let jobs: Record<string, [number, number]> = {}
/** Share of the whole that is known to be done */
let known = 0

const mark = (job: string, share: number, ms = 350) => {
  if (!jobs[job]) return
  jobs[job][1] = Math.max(jobs[job][1], Math.min(1, share))
  const all = Object.values(jobs)
  const now = all.reduce((n, [w, s]) => n + w * s, 0) / all.reduce((n, [w]) => n + w, 0)
  if (now <= known) return
  known = now
  pace = ms
  // Not for every bit that arrives, which would make it stutter
  drawing ||= window.setTimeout(draw, Math.max(0, drawn + 200 - performance.now()))
}

/** Where the front stands, from 0 to 1. The skeleton leaves a little room below its feet and above its head. */
const FEET = 97, HEAD = 94
const y = (share: number) => `translateY(${FEET - HEAD * share}%)`
const at = () => {
  const now = new DOMMatrix(getComputedStyle(front).transform).f / (front.offsetHeight || 1)
  return Math.min(1, Math.max(0, (FEET - now * 100) / HEAD))
}

/** On the way: to what is known to be done, and then on its own a little further, ever more slowly. The browser
 *  moves it by itself, so it goes on while the page is busy with starting the renderer. Safari only does so for
 *  smooth curves, not for steps. */
let drawing = 0, drawn = -1e3, pace = 0, moves: Animation[] = []

/** When a curve from 0 to 1, given as in styles, gets to a share of its way */
const curve = (x1: number, y1: number, x2: number, y2: number) => {
  const at = (a: number, b: number, s: number) => 3 * a * s * (1 - s) ** 2 + 3 * b * s * s * (1 - s) + s ** 3
  const when = (share: number) => {
    let lo = 0, hi = 1
    for (let i = 0; i < 16; i++) {
      const s = (lo + hi) / 2
      if (at(y1, y2, s) < share) lo = s
      else hi = s
    }
    return at(x1, x2, hi)
  }
  return { easing: `cubic-bezier(${x1}, ${y1}, ${x2}, ${y2})`, when }
}
const CATCH_UP = curve(0.3, 0.6, 0.4, 1), CREEP = curve(0.2, 0.5, 0.5, 1)

/** All numbers stand below each other in a window that shows one. The browser moves them like the line, a number
 *  at a time, so they go on together with it. As one jump after another, which Safari can do beside the page. */
const LINE = 16
number.textContent = Array.from({ length: 101 }, (_, n) => `${n}%`).join('\n')
const count100 = (share: number) => Math.floor(share * 100 + 1e-6)
const show = (n: number) => `translateY(${-n * LINE}px)`
const draw = () => {
  drawing = 0
  drawn = performance.now()
  const from = at(), to = Math.max(from, known), far = known < 1 ? Math.max(to, Math.min(0.985, known + (1 - known) * 0.24)) : 1
  const on = 200 + (far - to) * 40000, time = pace + on
  const numbers: Keyframe[] = [{ transform: show(count100(from)), offset: 0 }]
  for (let n = count100(from) + 1; n <= count100(far); n++) {
    const s = n / 100, t = s <= to ? CATCH_UP.when((s - from) / (to - from)) * pace : pace + CREEP.when((s - to) / (far - to)) * on
    const offset = Math.min(1, t / time)
    numbers.push({ transform: show(n - 1), offset }, { transform: show(n), offset })
  }
  numbers.push({ transform: show(count100(far)), offset: 1 })
  const old = moves
  moves = [
    front.animate([
      { transform: y(from), offset: 0, easing: CATCH_UP.easing },
      { transform: y(to), offset: pace / time, easing: CREEP.easing },
      { transform: y(far), offset: 1 },
    ], { duration: time, fill: 'forwards' }),
    number.animate(numbers, { duration: time, fill: 'forwards' }),
  ]
  old.forEach((m) => m.cancel())
}

/** For screen readers */
let telling = 0
const tell = (share = at()) => box.setAttribute('aria-valuenow', String(count100(share)))

const waiting = new Map<string, Promise<Response>>()

/** What the first picture took stays on the device, so that a later visit need not ask for it. Only files that
 *  have a mark of their content in their address, which never change. */
const shelf = async () => (typeof caches === 'undefined' ? undefined : caches.open('human-body').catch(() => undefined))
const lasting = (url: string) => /[.-][\w-]{8}\.(bin|wasm)$|\.bin\?/.test(url)
let kept = false
try {
  kept = !!localStorage.getItem('human-body-kept')
} catch { /* not allowed */ }
const asked = new Set<string>()
const keepAll = async () => {
  const on = await shelf()
  if (!on) return
  const old = (await on.keys()).map((r) => r.url.slice(location.origin.length)), all = [...asked].filter(lasting)
  await Promise.all([...old.filter((u) => !asked.has(u)).map((u) => on.delete(u)), ...all.filter((u) => !old.includes(u)).map((u) => on.add(u))])
  localStorage.setItem('human-body-kept', '1')
}

const get = async (url: string, init?: RequestInit) => {
  asked.add(url)
  const here = kept && lasting(url) ? await (await shelf())?.match(url) : undefined
  if (here) return here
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

const programs = new Map<Kind, Promise<Engine>>()
/** Settles once the program is there. It gets ready to run beside the app's own code. */
const engine = (kind: Kind) => {
  const e = PLAN.engine[kind]
  const there = ask(kind, e.url, e.size, e.sent, {})
  const program = (async () => {
    const mod = (await import(e.code)) as Engine
    await mod.default({ module_or_path: early.take(kind)! })
    return mod
  })()
  program.catch(() => {})
  programs.set(kind, program)
  return there
}

/** `likely`: the renderer to ask for before it is sure which one it will be */
const begin = (likely: Kind, sure: Promise<Kind>): Promise<Kind> => {
  jobs = { app: [2.5e5, 0], start: [9e5, 0], picture: [1.5e5, 0] }
  known = 0
  waiting.clear()
  pace = 350
  clearTimeout(drawing)
  draw()
  telling = window.setInterval(() => tell(), 250)
  const kind = sure.then((k) => {
    if (k !== likely) {
      delete jobs[likely]
      programs.delete(likely)
      void engine(k).catch(() => {})
    }
    return k
  })
  const first = Promise.allSettled([
    engine(likely),
    ...[...PLAN.files, ...(her ? PLAN.hers : [])].map(([url, size, how]) => ask(url, url, size, size, how)),
  ])
  for (const url of PLAN.next) keep(url, first.then(() => get(url)))
  return kind
}

let unpacker: Worker | undefined
try {
  if (PLAN.worker) {
    unpacker = new Worker(PLAN.worker, { type: 'module' })
    unpacker.onerror = () => (unpacker = undefined)
  }
} catch { /* not allowed here */ }

const gpu = new URLSearchParams(location.search).has('gl') ? undefined : (navigator as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu

const early: Early = {
  kind: undefined!,
  body: her ? 'female' : 'male',
  styled: new Promise((done) => {
    if (!PLAN.css) return done()
    // Styles for print hold nothing up. Once here they are for the screen.
    const link = Object.assign(document.createElement('link'), { rel: 'stylesheet', media: 'print', href: PLAN.css, onerror: () => done() })
    link.onload = () => {
      link.media = 'all'
      done()
    }
    document.head.append(link)
  }),
  take(name) {
    const job = waiting.get(name)
    waiting.delete(name)
    return job
  },
  program(kind) {
    const job = programs.get(kind)
    programs.delete(kind)
    return job
  },
  worker() {
    const it = unpacker
    unpacker = undefined
    return it
  },
  mark,
  engine: (kind) => void engine(kind).catch(() => {}),
  room() {
    const { left, top, right, bottom } = box.getBoundingClientRect()
    return { l: left, t: top, r: innerWidth - right, b: innerHeight - bottom }
  },
  again(kind) {
    // The picture that was lost may have shown anything: no skeleton this time
    delete box.dataset.still
    moves.forEach((m) => m.cancel())
    box.hidden = false
    delete box.dataset.done
    clearInterval(telling)
    this.kind = begin(kind, Promise.resolve(kind))
    mark('app', 1)
  },
  end() {
    clearTimeout(drawing)
    for (const job in jobs) jobs[job][1] = 1
    known = 1
    pace = 200
    draw()
    clearInterval(telling)
    tell(1)
    box.dataset.done = ''
    // Once the rest of the body has arrived as well
    setTimeout(() => void keepAll().catch(() => {}), 8000)
    setTimeout(() => {
      if (!('done' in box.dataset)) return
      box.hidden = true
    }, 700)
  },
  stop() {
    box.hidden = true
    clearInterval(telling)
  },
}
early.kind = begin(gpu ? 'webgpu' : 'webgl', (async () => (gpu && (await gpu.requestAdapter().catch(() => null)) ? 'webgpu' : 'webgl'))())
Object.assign(window, { __early: early })
