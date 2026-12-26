// The stage: owns the renderer and its canvas, brings in geometry as it is needed, keeps the
// picture as sharp as the device can afford, and turns gestures into camera moves.
import type { Body } from '../engine/webgpu/engine.js'
import type { Kind } from '../early.ts'
import { LINES, Ways } from '../flow/ways.ts'
import { early } from '../start.ts'
import { Atlas, type Content, type Manifest, type Sex } from './atlas.ts'
import type { PackSpec } from './unpack.ts'
import { address, fixed, read, readPack } from './files.ts'
import { Loader } from './loader.ts'
import { aside } from './pipelines.ts'

export interface Insets { l: number; t: number; r: number; b: number }
export interface Touch { part: number; at: [number, number, number] | null; x: number; y: number }

export interface Gestures {
  tap?(t: Touch): void
  doubleTap?(t: Touch): void
  hover?(t: Touch | null): void
  /** the person has taken hold of the camera */
  grab?(): void
}

/** 0 phone, 1 laptop, 2 desktop */
export type Tier = 0 | 1 | 2

const BASE = `${import.meta.env.BASE_URL}atlas/`
const PIXELS = [1.7e6, 3.3e6, 5.2e6]
const FULL: [number, number, number][] = [[1.0, 96, 1], [0.8, 110, 4], [0.6, 160, 4]]

export function guessTier(): Tier {
  const nav = navigator as Navigator & { deviceMemory?: number }
  if (matchMedia('(pointer: coarse)').matches && Math.min(screen.width, screen.height) < 700) return 0
  return (nav.hardwareConcurrency ?? 4) >= 8 && (nav.deviceMemory ?? 8) >= 8 ? 2 : 1
}

/** Bytes a vertex takes in the streams of a pack: position, skin, surface, shade */
const MESH = [8, 8, 8, 4]
/** Seconds in which one body turns into the other, as in `crates/engine/src/shape.rs` */
const TURN = 1.3
/** How much is handed to the graphics chip in one frame */
const SLICE = 1.5e6

/** The next frame, or soon after for a page that is not being drawn */
const frame = () => new Promise<void>((r) => {
  const late = setTimeout(r, 100)
  requestAnimationFrame(() => {
    clearTimeout(late)
    r()
  })
})

/** What to ask the loader for: one system at a level of detail */
function specOf(man: Manifest, i: number, level: number): PackSpec {
  const { levels } = man.systems[i], d = levels[level]
  const base = levels.slice(0, level).reduce((n, l) => n + l.verts, 0)
  return { url: BASE + d.file, sizes: d.sizes, count: d.verts, strides: MESH, corners: { count: d.indices, old: d.old, base } }
}

/** Share of the pixels that is left each time the graphics chip gave up under the picture */
const RELIEF = 0.6

/** Neither WebGPU nor WebGL 2 would start */
export class NoGraphics extends Error {}

async function readIndex<T>(name: string): Promise<[T, Uint8Array<ArrayBuffer>]> {
  const [url, how] = fixed(`atlas/${name}`)
  const bytes = await read(url, await early.take(url)?.catch(() => undefined), how)
  return [JSON.parse(new TextDecoder().decode(bytes)) as T, bytes]
}

export const loadTexts = async () => (await readIndex<Record<string, { l?: string; t?: string; u?: string }>>('about.bin'))[0]

export class Stage {
  readonly canvas: HTMLCanvasElement
  readonly body: Body
  private readonly man: Manifest
  private readonly content: Content
  /** the body on show, or the one that it is turning into */
  atlas: Atlas
  /** joint name to slot */
  readonly dofs = new Map<string, number>()
  readonly gpu: Kind
  tier: Tier
  gestures: Gestures = {}
  /** called on every frame before drawing; return true to keep the clock running */
  readonly tickers = new Set<(dt: number) => boolean>()
  /** called after a frame in which the camera or the body moved */
  readonly followers = new Set<() => void>()
  /** called once when the graphics chip has let go of the picture, as phones do to pages in the background */
  lost: (() => void) | null = null
  gone = false

  private loader: Loader
  private bodies = new Map<Sex, { atlas: Atlas; ways?: Ways }>()
  private lines: Uint8Array | null = null
  private level: number[]
  private wanted: string[] = []
  private inset: Insets = { l: 0, t: 0, r: 0, b: 0 }
  private css = { w: 1, h: 1 }
  private scale = 1
  private raf = 0
  private last = 0
  private quiet = 0
  // Resolution while things move, relative to a still
  private motion = 1
  private ceiling = 1
  private pace = 16
  private paced = 0
  private lastMove = -1e9
  private lastFrame = 0
  // How long each sample of a still takes, and how far samples have been lightened for it
  private rest = 16
  private rested = 0
  private lighter = 0

  /** How often the chip could not keep up with this page: with every time the picture asks less of it */
  private strain: number

  static async open(canvas: HTMLCanvasElement, tier: Tier, sex: Sex, strain = 0): Promise<Stage> {
    const loader = new Loader()
    try {
      return await Stage.start(canvas, tier, sex, strain, loader)
    } catch (e) {
      loader.close()
      throw e
    }
  }

  private static async start(canvas: HTMLCanvasElement, tier: Tier, sex: Sex, strain: number, loader: Loader): Promise<Stage> {
    const files = Promise.all([readIndex<Manifest>('atlas.bin'), readIndex<Content>('content.bin')])
    // The shapes of the first picture are unpacked while the renderer starts
    files.then(([[man]]) => ['bone', 'joint'].forEach((k) => loader.ahead(specOf(man, man.systems.findIndex((s) => s.key === k), 0)))).catch(() => {})
    const start = async (kind: Kind) => {
      const ours = async () => {
        const mod = kind === 'webgpu' ? await import('../engine/webgpu/engine.js') : await import('../engine/webgl/engine.js')
        await mod.default()
        return mod
      }
      const mod = (await early.program(kind)?.catch(() => undefined)) ?? await ours()
      const [[, bytes]] = await files
      // The chip can also give up now, when there is no stage yet to hear of it
      let gone!: (e: Error) => void, late = false
      const lost = new Promise<never>((_, no) => (gone = no)), hear = () => gone(new Error('The graphics chip stopped'))
      lost.catch(() => {})
      addEventListener('gpulost', hear)
      const making = mod.Body.create(canvas, bytes, tier, (share: number) => early.mark('start', share), kind === 'webgpu' ? aside() : undefined) as Promise<Body>
      making.then((b) => late && b.free()).catch(() => {})
      try {
        return await Promise.race([making, lost])
      } catch (e) {
        late = true
        throw new NoGraphics(String(e))
      } finally {
        removeEventListener('gpulost', hear)
      }
    }
    let kind = await early.kind
    let body: Body
    try {
      body = await start(kind)
    } catch (e) {
      if (kind === 'webgl') throw e
      // A canvas that has been offered to WebGPU cannot be used for WebGL
      const fresh = canvas.cloneNode() as HTMLCanvasElement
      canvas.replaceWith(fresh)
      canvas = fresh
      kind = 'webgl'
      early.engine(kind)
      body = await start(kind)
    }
    const [[man], [content]] = await files
    return new Stage(canvas, body, man, content, sex, kind, tier, strain, loader)
  }

  private constructor(canvas: HTMLCanvasElement, body: Body, man: Manifest, content: Content, sex: Sex, gpu: Kind, tier: Tier, strain: number, loader: Loader) {
    this.canvas = canvas
    this.body = body
    this.man = man
    this.content = content
    this.atlas = this.atlasOf(sex)
    this.gpu = gpu
    this.tier = tier
    this.strain = strain
    this.loader = loader
    this.level = man.systems.map(() => -1)
    man.dofs.forEach((d, i) => this.dofs.set(d.name, i))
    this.size = new ResizeObserver(() => this.measure())
    this.size.observe(canvas)
    this.measure()
    this.listen()
    canvas.addEventListener('webglcontextlost', this.lose)
    addEventListener('gpulost', this.lose)
  }

  private size: ResizeObserver
  private lose = () => {
    if (this.gone) return
    this.halt()
    // The news may come in the middle of work for the renderer, which can then not be asked anything
    setTimeout(() => this.lost?.())
  }

  private halt() {
    this.gone = true
    cancelAnimationFrame(this.raf)
    clearTimeout(this.closerTimer)
    this.size.disconnect()
    this.loader.close()
    removeEventListener('gpulost', this.lose)
  }

  /** Give back what the renderer holds. Nothing may be asked of the stage after this. */
  close() {
    if (!this.gone) this.halt()
    try {
      this.body.free()
    } catch (e) {
      // It broke off in the middle of something
      console.error(e)
    }
  }

  private heading = new Float32Array([0, 0.9, 0, 0, 0, 1])
  /** Where the camera is heading: x, y, z, yaw, pitch and span. Also when the renderer cannot say it any more. */
  view(): Float32Array {
    try {
      this.heading = Float32Array.from(this.body.view(true))
    } catch { /* as it was */ }
    return this.heading
  }

  // ---- Loading ----

  /** Bring in one system at a level of detail: 0 coarse, 1 good, 2 fine */
  async fetch(system: string, level: number): Promise<void> {
    const { systems } = this.man
    const i = systems.findIndex((s) => s.key === system)
    if (i < 0) return
    const d = systems[i].levels[level]
    const bytes = await this.loader.load(specOf(this.man, i, level))
    // A big pack goes to the graphics chip over several frames, so that none of them has to wait for it
    let from = 0, sent = 0
    for (let stream = 0; stream < 5; stream++) {
      const stride = MESH[stream] ?? 4, end = stream < 4 ? from + d.verts * stride : bytes.length
      for (let at = from; at < end; at += SLICE) {
        if (sent >= SLICE) {
          await frame()
          sent = 0
        }
        if (this.gone) return
        const slice = bytes.subarray(at, Math.min(end, at + SLICE))
        this.body.put(i, level, stream, (at - from) / stride, slice)
        sent += slice.length
      }
      from = end
    }
    if (this.gone) return
    this.body.complete(i, level)
    this.level[i] = Math.max(this.level[i], level)
    this.wake()
  }

  async fetchLines(): Promise<void> {
    const l = this.man.lines
    const bytes = await this.loader.load({ url: BASE + l.file, sizes: l.sizes, count: l.points, strides: LINES })
    if (this.gone) return
    this.body.lines(bytes)
    this.lines = bytes
    while (!this.gone && this.body.weave(3000)) await frame()
    this.wake()
  }

  /** Where vessels lead in the body on show, once they have arrived */
  get ways(): Ways | null {
    const b = this.bodies.get(this.atlas.sex)!
    return this.lines && (b.ways ??= new Ways(this.lines, this.atlas))
  }

  // ---- The two bodies ----

  atlasOf(sex: Sex): Atlas {
    let b = this.bodies.get(sex)
    if (!b) {
      b = { atlas: new Atlas(this.man, this.content, sex, sex === 'female' ? (p) => this.body.carry(p, false) : undefined) }
      this.bodies.set(sex, b)
    }
    return b.atlas
  }

  private shaped: Promise<void> | null = null
  /** Bring in the fields that turn the man's body into the woman's */
  fetchShape(): Promise<void> {
    const get = async () => {
      const url = BASE + this.man.shape.file
      const bytes = await readPack(url, await early.take(address(url))?.catch(() => undefined))
      if (!this.gone) this.body.shape(bytes)
    }
    return (this.shaped ??= get().catch((e) => {
      this.shaped = null
      throw e
    }))
  }

  private hers: Promise<unknown> | null = null
  /** The same, and what only she has */
  async fetchHer(): Promise<void> {
    const have = this.level[this.man.systems.findIndex((s) => s.key === 'woman')] >= 0
    await (this.hers ??= Promise.all([this.fetchShape(), have || this.fetch('woman', 0)]).catch((e) => {
      this.hers = null
      throw e
    }))
  }

  /** Turn into the other body. For the woman, once `fetchHer` is through. */
  become(sex: Sex) {
    if (this.atlas.sex === sex) return
    this.atlas = this.atlasOf(sex)
    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches, secs = calm ? 0 : TURN
    this.body.turn_into(sex === 'female' ? 1 : 0, calm)
    // The camera goes with what it looks at
    if (this.homing) this.home(secs, this.homing.yaw, this.homing.pitch)
    else {
      const [x, y, z, yaw, pitch, span] = this.body.view(true)
      const [ax, ay, az, bx, by, bz, cx, cy, cz] = this.body.carry(Float32Array.of(x, y - span, z, 0, x, y, z, 0, x, y + span, z, 0), sex === 'male')
      this.body.fly(bx, by, bz, yaw, pitch, Math.hypot(cx - ax, cy - ay, cz - az) / 2, secs)
    }
    this.wake()
  }

  /** Be the woman before anything has been drawn, once `fetchShape` is through */
  begin() {
    this.body.turn_into(1, true)
    if (this.homing) this.home(0, this.homing.yaw, this.homing.pitch)
  }

  /** Takes the body to the pose it is on its way to, and gives back what undoes that. The player sees to it. */
  arrive: () => () => void = () => () => {}

  /** Work something out for the body as it will be, though it is still turning into the other one or moving */
  ahead<T>(work: () => T): T {
    this.body.ahead(true)
    const back = this.arrive()
    try {
      return work()
    } finally {
      back()
      this.body.ahead(false)
    }
  }

  /** Box around some parts as seen from a direction */
  extent = (parts: ArrayLike<number>, yaw: number, pitch: number) => this.ahead(() => this.body.extent(Uint32Array.from(parts), yaw, pitch))

  /** How much of some parts shows from each of several directions, a yaw and a pitch each, in square metres:
   *  as things are, and if there were nothing else */
  shown(parts: ArrayLike<number>, ways: [number, number][]): { seen: number[]; open: number[] } {
    const out = [...this.body.shown(Uint32Array.from(parts), Float32Array.from(ways.flat()))]
    return { seen: out.filter((_, i) => i % 2 === 0), open: out.filter((_, i) => i % 2 === 1) }
  }

  /** Bring out the grain of tissue, which the first picture did without */
  async grain(): Promise<void> {
    while (!this.gone && this.body.grain()) await frame()
    this.wake()
  }

  /** The renderer is getting something ready */
  private making = false
  /** Get ready, one at a time, what else the first picture did without. Safari shows no frame meanwhile and holds
   *  up the page that wants to, so all that is not on show yet waits for moments in which nothing moves. */
  async prepare(): Promise<void> {
    const rest = (ms: number) => new Promise((r) => setTimeout(r, ms))
    // The body has just appeared, and is about to change
    this.lastMove = performance.now()
    for (let more = true; more && !this.gone;) {
      const now = this.body.lacks()
      if (!now && performance.now() - this.lastMove < 600) {
        await rest(100)
        continue
      }
      this.making = true
      more = (await this.body.prepare()) as boolean
      this.making = false
      if (this.gone) return
      if (this.gpu === 'webgl') this.body.try_out()
      this.wake()
      if (!now) await rest(250)
    }
  }

  /** Settles when what has been brought in so far is on the screen */
  async drawn(): Promise<void> {
    // The clock is running, and its turn in the next frame comes before this one
    this.wake()
    await frame()
    if (!this.gone) await this.body.drawn()
  }

  private busy = false
  /** Name the systems on show, most important first, so their detail arrives first */
  async refine(systems: string[]) {
    this.wanted = systems
    if (this.busy || this.gone) return
    this.busy = true
    try {
      for (;;) {
        const next = this.nextPack()
        if (!next) break
        await this.fetch(...next)
        // Let drawing and gestures breathe between packs
        await new Promise((r) => setTimeout(r, 60))
      }
      // With everything there, the other body is best brought in before anyone asks for it, unless that costs money
      if (this.tier > 0 && !(navigator as { connection?: { saveData?: boolean } }).connection?.saveData) await this.fetchHer()
    } catch {
      // Detail is a bonus: the coarser body stays usable without it
    }
    this.busy = false
  }

  private nextPack(): [string, number] | null {
    const keys = this.man.systems.map((s) => s.key)
    const all = [...this.wanted, ...keys.filter((k) => !this.wanted.includes(k) && (k !== 'woman' || this.atlas.sex === 'female'))]
    const at = (k: string) => this.level[keys.indexOf(k)]
    for (const k of this.wanted) if (at(k) === 0) return [k, 1]
    // A phone gets the finest shapes only of what fills its screen, and none once it has had enough
    const close = this.body.view(true)[5] < 0.34 && !this.strain
    if (this.tier > 0 || close) for (const k of this.wanted) if (at(k) === 1) return [k, 2]
    for (const k of all) if (at(k) === 0) return [k, 1]
    if (this.tier === 2) for (const k of all) if (at(k) === 1) return [k, 2]
    return null
  }

  // ---- Clock ----

  private stirred = false
  wake() {
    if (this.gone) return
    this.quiet = 0
    this.stirred = true
    if (!this.raf) this.raf = requestAnimationFrame(this.tick)
  }

  private tick = (ms: number) => {
    this.raf = 0
    if (this.gone) return
    const dt = Math.min(0.1, Math.max(0.001, (ms - this.last) / 1000))
    this.last = ms
    let busy = false
    for (const t of this.tickers) busy = t(dt) || busy
    // A picture at rest can wait with its next touch of light
    if (this.making && !busy && !this.stirred && this.body.samples() > 0) {
      this.lastFrame = ms
      this.raf = requestAnimationFrame(this.tick)
      return
    }
    this.stirred = false
    const resized = this.canvas.width !== this.width() || this.canvas.height !== this.height()
    if (resized) this.resize()
    let drew: boolean
    try {
      drew = this.body.frame(ms / 1000)
    } catch (e) {
      // Whatever it was, a new picture is better than one that stands still
      console.error(e)
      return this.lose()
    }
    // A new resolution starts the picture over without anything having moved
    const moved = drew && this.body.samples() === 0 && !resized
    if (moved) {
      this.view()
      for (const f of this.followers) f()
    }
    this.adapt(ms, drew, moved)
    this.quiet = drew || busy ? 0 : this.quiet + 1
    if (this.quiet < 30 || !this.sharp()) this.raf ||= requestAnimationFrame(this.tick)
  }

  /** Trade sharpness for smoothness while things move, and give it back once they rest */
  private adapt(ms: number, drew: boolean, moved: boolean) {
    const gap = ms - this.lastFrame
    this.lastFrame = ms
    if (!drew) return
    if (this.making) {
      // Says nothing about how fast the chip draws
      if (moved) this.lastMove = ms
      return
    }
    if (!moved) {
      this.paced = 0
      this.rest += (Math.min(gap, 400) - this.rest) * 0.15
      // On a slow chip a still would take many seconds to finish, and hold up the next touch
      if (gap > 1500) this.rested = 0
      else if (++this.rested > 14 && this.rest > 38 && this.lighter < 2) {
        this.lighter++
        this.rested = 0
        this.rest = 16
        // Fewer lights in each sample first, then simpler shapes: the finished picture barely changes
        this.body.lighten(Math.max(this.lighter > 1 ? 1.1 : 0, FULL[this.tier][0]), 1)
      }
      return
    }
    this.rested = 0
    const flowing = ms - this.lastMove < 250
    this.lastMove = ms
    if (!flowing) return
    this.pace += (Math.min(gap, 120) - this.pace) * 0.12
    if (++this.paced < 20) return
    if (this.pace > 23 && this.motion > 0.45) {
      this.ceiling = this.motion * 0.97
      this.motion = Math.max(0.45, this.motion * (this.pace > 40 ? 0.7 : 0.86))
      this.paced = 0
      this.pace = 16
    } else if (this.pace < 17.4 && this.motion < this.ceiling * 0.9 && this.paced > 400) {
      this.motion = Math.min(1, this.motion * 1.1)
      this.paced = 0
    }
  }

  private sharp = () => this.canvas.width === Math.max(1, Math.round(this.css.w * this.scale))
  private still = () => performance.now() - this.lastMove > 140
  private factor = () => this.scale * (this.still() ? 1 : this.motion)
  private width = () => Math.max(1, Math.round(this.css.w * this.factor()))
  private height = () => Math.max(1, Math.round(this.css.h * this.factor()))

  private measure() {
    const r = this.canvas.getBoundingClientRect()
    if (!r.width || !r.height) return
    this.css = { w: r.width, h: r.height }
    this.scale = Math.min(devicePixelRatio || 1, Math.sqrt((PIXELS[this.tier] * RELIEF ** this.strain * (this.gpu === 'webgl' ? 0.75 : 1)) / (r.width * r.height)))
    this.resize()
    this.wake()
  }

  private resize() {
    this.canvas.width = this.width()
    this.canvas.height = this.height()
    this.body.resize(this.canvas.width, this.canvas.height)
    this.applyInset(true)
  }

  setTier(t: Tier) {
    this.tier = t
    this.lighter = 0
    this.body.effort(...FULL[t])
    this.measure()
  }

  /** Device pixels per CSS pixel right now */
  private get px() {
    return this.canvas.width / this.css.w
  }

  // ---- Camera ----

  /** Room taken by the interface on each side, in CSS pixels */
  setInset(i: Insets, snap = false) {
    const same = i.l === this.inset.l && i.t === this.inset.t && i.r === this.inset.r && i.b === this.inset.b
    if (same) return
    this.inset = i
    this.applyInset(snap)
    // Until someone takes the camera, the whole body keeps fitting whatever room there is
    if (this.homing) this.home(this.homing.secs, this.homing.yaw, this.homing.pitch)
    this.wake()
  }
  private homing: { yaw: number; pitch: number; secs: number } | null = null

  /** The area beside the interface, in CSS pixels */
  free() {
    const { l, t, r, b } = this.inset
    return { l, t, r: this.css.w - r, b: this.css.h - b }
  }

  private applyInset(snap: boolean) {
    const { l, t, r, b } = this.inset, k = this.px
    this.body.inset(l * k, t * k, r * k, b * k, snap)
  }

  /** Fly to where some parts fill the free area, seen from a direction */
  frame(parts: number[], yaw: number, pitch: number, { margin = 1.15, least = 0.05, secs = 1.1 } = {}) {
    if (!parts.length) return
    this.goTo(this.extent(parts, yaw, pitch), yaw, pitch, { margin, least, secs })
  }

  goTo(extent: Float32Array, yaw: number, pitch: number, { margin = 1.15, least = 0.05, secs = 1.1 } = {}) {
    this.homing = null
    const [x, y, z, span] = this.body.fit(extent, yaw, pitch, margin)
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) secs = 0
    this.body.fly(x, y, z, yaw, pitch, Math.max(least, span), secs)
    this.wake()
  }

  /** The whole body */
  home(secs = 1.1, yaw = 0.42, pitch = 0.05) {
    const { system, man } = this.atlas
    const bones: number[] = []
    for (let i = 0; i < man.count; i++) if (system[i] === 'bone') bones.push(i)
    this.frame(bones, yaw, pitch, { margin: 1.06, secs })
    this.homing = { yaw, pitch, secs: secs && 0.5 }
  }

  turn(yaw: number, pitch: number) {
    this.homing = null
    this.body.orbit(yaw, pitch)
    this.wake()
  }

  zoomBy(f: number, x = this.css.w / 2, y = this.css.h / 2) {
    this.homing = null
    this.body.zoom(f, x * this.px, y * this.px)
    this.wake()
    this.closer()
  }

  private closerTimer = 0
  private closer() {
    clearTimeout(this.closerTimer)
    this.closerTimer = window.setTimeout(() => void this.refine(this.wanted), 500)
  }

  /** CSS position and depth of points in the body */
  project(points: number[] | Float32Array): Float32Array {
    const p = this.body.project(points)
    const k = 1 / this.px
    for (let i = 0; i < p.length; i += 3) {
      p[i] *= k
      p[i + 1] *= k
    }
    return p
  }

  pick(x: number, y: number, tolerance: number): Touch {
    if (this.gone) return { part: -1, at: null, x, y }
    const [part, a, b, c] = this.body.pick(x * this.px, y * this.px, tolerance * this.px)
    return { part, at: part >= 0 ? [a, b, c] : null, x, y }
  }

  // ---- Gestures ----

  private listen() {
    const c = this.canvas
    const down = new Map<number, { x: number; y: number }>()
    let moved = false, began = 0, start = { x: 0, y: 0 }, trail: { x: number; y: number; t: number }[] = [], lastTap = { t: 0, x: 0, y: 0 }
    const local = (e: PointerEvent | WheelEvent) => {
      const r = c.getBoundingClientRect()
      return { x: e.clientX - r.left, y: e.clientY - r.top }
    }
    // A sweep across the short side of the screen turns the body half way round
    const feel = () => Math.PI / Math.min(720, Math.max(320, Math.min(this.css.w, this.css.h)))

    c.addEventListener('pointerdown', (e) => {
      c.setPointerCapture(e.pointerId)
      const p = local(e)
      down.set(e.pointerId, p)
      if (down.size === 1) {
        moved = false
        began = e.timeStamp
        start = p
        trail = [{ ...p, t: e.timeStamp }]
        this.body.fling(0, 0)
      } else moved = true
      this.gestures.hover?.(null)
    })
    c.addEventListener('pointermove', (e) => {
      const p = local(e)
      const was = down.get(e.pointerId)
      if (!was) {
        if (e.pointerType === 'mouse') this.hoverAt(p)
        return
      }
      if (!moved) {
        if (Math.hypot(p.x - start.x, p.y - start.y) < (e.pointerType === 'mouse' ? 4 : 9)) return
        moved = true
        this.homing = null
        this.gestures.grab?.()
      }
      const dx = p.x - was.x, dy = p.y - was.y
      if (down.size === 1) {
        if (e.buttons & 6 || e.shiftKey) this.body.pan(dx * this.px, dy * this.px)
        else {
          this.body.orbit(dx * feel(), dy * feel())
          trail.push({ ...p, t: e.timeStamp })
          while (trail.length > 2 && e.timeStamp - trail[0].t > 90) trail.shift()
        }
      } else {
        const others = [...down].filter(([id]) => id !== e.pointerId)
        const o = others[0][1]
        const before = Math.hypot(was.x - o.x, was.y - o.y), after = Math.hypot(p.x - o.x, p.y - o.y)
        const mx = (p.x + o.x) / 2, my = (p.y + o.y) / 2
        if (before > 1 && after > 1) this.body.zoom(before / after, mx * this.px, my * this.px)
        this.body.pan((dx / 2) * this.px, (dy / 2) * this.px)
        this.closer()
      }
      down.set(e.pointerId, p)
      this.wake()
    })
    const up = (e: PointerEvent) => {
      if (!down.delete(e.pointerId)) return
      const p = local(e)
      if (down.size) return
      if (moved) {
        const a = trail[0]
        const dt = (e.timeStamp - a.t) / 1000
        if (trail.length > 1 && dt > 0.01 && e.timeStamp - trail[trail.length - 1].t < 50) this.body.fling(((p.x - a.x) * feel()) / dt, ((p.y - a.y) * feel()) / dt)
        this.wake()
        return
      }
      if (e.type === 'pointercancel' || e.timeStamp - began > 600) return
      const t = this.pick(p.x, p.y, e.pointerType === 'mouse' ? 3 : 12)
      if (e.timeStamp - lastTap.t < 340 && Math.hypot(p.x - lastTap.x, p.y - lastTap.y) < 24) {
        lastTap = { t: 0, x: 0, y: 0 }
        this.gestures.doubleTap?.(t)
      } else {
        lastTap = { t: e.timeStamp, ...p }
        this.gestures.tap?.(t)
      }
    }
    c.addEventListener('pointerup', up)
    c.addEventListener('pointercancel', up)
    c.addEventListener('pointerleave', () => {
      this.hovering = null
      this.gestures.hover?.(null)
    })
    c.addEventListener('contextmenu', (e) => e.preventDefault())
    c.addEventListener('wheel', (e) => {
      e.preventDefault()
      const p = local(e)
      const d = e.deltaY * (e.deltaMode === 1 ? 18 : e.deltaMode === 2 ? 300 : 1)
      this.zoomBy(Math.exp(Math.max(-60, Math.min(60, d)) * (e.ctrlKey ? 0.011 : 0.0026)), p.x, p.y)
      this.gestures.grab?.()
    }, { passive: false })
    // Safari sends its own pinch events on a trackpad
    let pinch = 1
    c.addEventListener('gesturestart', (e) => {
      e.preventDefault()
      pinch = 1
    })
    c.addEventListener('gesturechange', (e) => {
      e.preventDefault()
      const g = e as Event & { scale: number; clientX: number; clientY: number }
      const r = c.getBoundingClientRect()
      this.zoomBy(pinch / g.scale, g.clientX - r.left, g.clientY - r.top)
      pinch = g.scale
    })
  }

  private hovering: { x: number; y: number } | null = null
  private hoverAt(p: { x: number; y: number }) {
    const first = !this.hovering
    this.hovering = p
    if (!first) return
    requestAnimationFrame(() => {
      const q = this.hovering
      this.hovering = null
      if (q) this.gestures.hover?.(this.pick(q.x, q.y, 2))
    })
  }
}
