// Carries out the choices in the store on the stage: what is drawn, where the camera goes, and what moves.
import { isMissing, pause } from './again.ts'
import { compose, kindOf, sheeted, type Scene } from './body/looks.ts'
import type { Entity, Side } from './body/atlas.ts'
import type { Stage, Touch } from './body/stage.ts'
import { PACK, systemInfo } from './body/systems.ts'
import { breathsFor, phases } from './flow/heart.ts'
import { Signal } from './flow/signal.ts'
import type { Stop } from './flow/ways.ts'
import { bent, jointOf, least, midline, movers, sideAt, swingAt, swingOf, swingTime, turnAt, wayOf, type Joint, type Way } from './move/joints.ts'
import { MOVEMENTS } from './move/library.ts'
import { Player } from './move/player.ts'
import { roles, sideFor } from './move/roles.ts'
import { moment, pose } from './move/run.ts'
import { early } from './start.ts'
import { BLANK, get, set, watch, type State } from './store.ts'
import { clear, focusVessel, select, sendSignal } from './actions.ts'

export const ORIGIN = 0xd8483a
export const INSERTION = 0x4f79e4

/** Bones lifted away to show the brain */
const VAULT = new Set(['Frontal bone', 'Parietal bone', 'Occipital bone', 'Temporal bone', 'Sphenoid', 'Sphenoid bone', 'Ethmoid', 'Ethmoid bone'])

/** The way between the heart and a followed vessel, or between a lymph vessel and the neck */
export interface Route {
  parts: number[]
  metres: number
  /** what it leads through, from the heart or the neck on */
  via: Entity[]
  lymph: boolean
}

/** Something with a say of its own in how the body is drawn while exploring, such as a medical report */
export interface Guest {
  /** choose what stays solid */
  scene(s: Scene): void
  /** change how parts are drawn, four numbers for each */
  paint(looks: Float32Array): void
  /** set the colours for the present state */
  colours(): void
  /** what of its own a part belongs to */
  tap(part: number): number | null
}

/** Directions from all round, at some heights */
const round = (heights: number[]) => heights.flatMap((up) => Array.from({ length: 12 }, (_, i): [number, number] => [(i * Math.PI) / 6, up]))

export class Director {
  readonly player: Player
  readonly stage: Stage
  signal: Signal | null = null
  /** milliseconds into the followed signal */
  ms = 0
  signalPlaying = true
  route: Route | null = null
  guest: Guest | null = null
  private looks: Float32Array
  private reveal = 0
  private pump = 0

  constructor(stage: Stage) {
    this.stage = stage
    this.player = new Player(stage)
    this.looks = new Float32Array(stage.atlas.man.count * 4)
    this.unwatch = watch((now, before) => this.update(now, before))
    stage.gestures = {
      tap: (t) => this.tap(t),
      doubleTap: (t) => this.doubleTap(t),
      hover: (t) => {
        const e = t && t.part >= 0 ? stage.atlas.of(t.part) : undefined
        set({ hover: e?.index ?? null })
        stage.canvas.style.cursor = e ? 'pointer' : ''
      },
    }
    stage.tickers.add((dt) => this.tick(dt))
    stage.body.theme(get().theme === 'light')
    // Attachment areas are painted in the colours used by anatomy textbooks: red where a muscle starts, blue where it ends
    stage.atlas.man.parts.forEach((p, i) => {
      if (p.s !== 'patch') return
      const c = p.p?.[0] === 'o' ? ORIGIN : INSERTION
      stage.body.tint(i, c)
      if (p.x !== undefined) stage.body.tint(p.x, c)
    })
  }

  private unwatch: () => void
  close() {
    this.unwatch()
    this.stage.close()
  }

  // ---- Opening ----

  /** `view`: where the camera was, when this takes over from a picture that was lost */
  async open(view?: Float32Array) {
    const s = this.stage
    // Whoever chose the woman last time, or follows a link to her, sees her from the start
    const her = s.atlas.sex === 'female'
    if (view) this.look(view)
    else {
      // The interface is built once the body is there. Until then the start page knows how much room there is.
      s.setInset(early.room(), true)
      s.home(0, 0.5, 0.04)
    }
    this.draw(true)
    if (her) {
      // Before there is anything to draw, or the man's bones would show first
      await s.fetchShape()
      s.begin()
    }
    await Promise.all([s.fetch('bone', 0), s.fetch('joint', 0)])
    // The graphics driver gets ready for the first picture, and does not say how long it will be
    early.mark('picture', 0.4)
    early.mark('picture', 0.9, 900)
    if (!document.hidden) await s.drawn()
    if (s.gone) return
    early.end()
    set({ loaded: 1 })
    // The skeleton is there. Muscles wrap it from the deepest layer outward.
    // From here on there is a body to look at: what is held up on its way does not take that away again
    const whatever = async (job: () => Promise<void>): Promise<void> => {
      for (let k = 0; !s.gone; k++) {
        try {
          return await job()
        } catch (e) {
          if (isMissing(e)) throw e
          await pause(Math.min(6e4, 3000 * 2 ** k))
        }
      }
    }
    const bring = (k: string) => whatever(() => s.fetch(k, 0))
    const muscles = bring('muscle')
    void s.prepare()
    await s.grain()
    await muscles
    if (s.gone) return
    const calm = !!view || matchMedia('(prefers-reduced-motion: reduce)').matches
    const layers = s.atlas.layers
    if (calm) this.reveal = layers
    else for (let i = 1; i <= layers; i++) setTimeout(() => {
      this.reveal = Math.max(this.reveal, i)
      this.draw()
    }, i * 170)
    this.draw()
    await Promise.all([bring('brain'), whatever(() => s.fetchLines()), ...['heart', 'organ', 'skin', 'fat', 'fascia', 'lymph', 'patch', 'deep', 'artery', 'vein', 'nerve', ...(her ? ['woman'] : [])].map(bring)])
    if (s.gone) return
    if (view) {
      this.update(get(), { ...BLANK, body: get().body, theme: get().theme, quality: get().quality })
      this.look(view)
      set({ round: get().round + 1 })
    }
    this.whole = true
    this.wanted()
  }
  /** every system has arrived in its simplest shape */
  private whole = false

  private look([x, y, z, yaw, pitch, span]: Float32Array) {
    this.stage.body.fly(x, y, z, yaw, pitch, span, 0)
  }

  /** Ask for detail in what is on show first */
  private wanted() {
    if (!this.whole) return
    const s = get()
    const keys = new Set<string>()
    if (s.mode === 'move') ['muscle', 'bone', 'joint', 'brain'].forEach((k) => keys.add(k))
    if (s.mode === 'blood') ['heart', 'bone', 'organ'].forEach((k) => keys.add(k))
    if (s.mode === 'signals') ['brain', 'muscle', 'bone'].forEach((k) => keys.add(k))
    if (s.selected !== null) this.stage.atlas.ids(this.entity(s.selected), 'l', sheeted(s.shown)).forEach((i) => keys.add(this.stage.atlas.system[i]))
    if (s.mode === 'explore') s.shown.flatMap((k) => systemInfo(k).solid).forEach((k) => keys.add(PACK[k] ?? k))
    // Only a few of her own parts belong to any one system, but what they add matters most
    if (s.body === 'female') keys.add('woman')
    void this.stage.refine([...keys])
  }

  // ---- Following the store ----

  entity(i: number): Entity {
    return this.stage.atlas.entities[i]
  }

  private update(now: State, was: State) {
    const changed = (...k: (keyof State)[]) => k.some((x) => now[x] !== was[x])
    if (changed('theme')) this.stage.body.theme(now.theme === 'light')
    if (changed('quality')) this.applyQuality(now.quality)
    if (changed('body', 'mode', 'movement', 'side', 'load')) this.applyMovement(now, was)
    if (changed('playing', 'speed')) {
      this.player.speed = now.speed
      if (changed('playing')) this.player.pause(!now.playing)
    }
    if (changed('body', 'mode', 'contract', 'way', 'turn', 'selected', 'side', 'pumping')) this.applyHand(now, was)
    if (changed('body', 'mode', 'bpm', 'slow', 'held', 'vessel')) this.applyBlood(now, was)
    if (changed('body', 'mode', 'target', 'side')) this.applySignal(now, was)
    if (changed('body', 'mode', 'after')) this.guest?.colours()
    if (changed('body', 'mode', 'shown', 'peel', 'deep', 'selected', 'side', 'around', 'movement', 'solo', 'vessel', 'target', 'after', 'finding')) this.draw()
    if (changed('body', 'mode', 'shown', 'selected')) this.wanted()
    this.stage.wake()
  }

  /** Work out how every structure is drawn */
  draw(snap = false) {
    if (this.stage.gone) return
    const s = get(), { atlas } = this.stage
    const scene: Scene = { shown: s.shown, peel: s.peel, deep: s.deep, focus: [], cast: [], around: s.around, reveal: this.reveal, firm: [], patches: [] }
    if (s.mode === 'explore' && s.selected !== null) {
      const e = this.entity(s.selected)
      const sheet = sheeted(s.shown)
      scene.focus = atlas.ids(e, s.side, sheet)
      const deep = e.kind === 'Bone' || e.kind === 'Joint'
      if (!deep && this.within !== e.index) scene.firm = ['bone', 'joint']
      // A whole joint shows best between the bones it joins
      if (e.kind === 'Joint' && e.group) scene.firm = ['bone']
      if (e.kind === 'Organ' || e.kind === 'Heart' || e.kind === 'Brain and senses') scene.firm = []
      if (e.muscle && s.around !== 'solid') scene.patches = this.patchesOf(e, s.side)
      if (s.shown.includes('muscle')) scene.cast = this.crew
      // One fascia taken out of the sheet lies on the muscles that it wraps
      if (sheet && s.around !== 'solid' && (s.shown.includes('fascia') || atlas.system[scene.focus[0]] === 'fascia')) {
        scene.shown = [...s.shown, 'muscle']
        if (s.around === 'clear') scene.firm = [...scene.firm, 'muscle', 'eye']
      }
    }
    if (s.mode === 'explore') this.guest?.scene(scene)
    if (s.mode === 'move') {
      scene.shown = ['muscle']
      scene.peel = 0
      scene.firm = ['bone', 'joint', 'eye']
      const rows = this.player.rows
      scene.cast = rows.filter((r) => r.part.role === 'work').flatMap((r) => r.ids)
      if (s.solo !== null) {
        scene.focus = rows.filter((r) => r.entity.index === s.solo).flatMap((r) => r.ids)
        if (!scene.focus.length) scene.focus = atlas.ids(this.entity(s.solo), s.side)
        scene.cast = scene.cast.filter((i) => !scene.focus.includes(i))
      }
    }
    if (s.mode === 'blood') {
      scene.shown = this.route?.lymph ? ['vessel', 'lymph'] : ['vessel']
      scene.around = 'solid'
      if (this.route) scene.focus = this.route.parts
      scene.firm = ['heart']
    }
    if (s.mode === 'signals') {
      scene.shown = ['nerve']
      scene.around = 'solid'
      if (this.signal && s.target !== null) scene.focus = [...this.signal.parts, ...atlas.ids(this.entity(s.target), s.side)]
    }
    compose(atlas, scene, this.looks)
    const l = this.looks
    if (s.mode === 'explore') this.guest?.paint(l)
    if (s.mode === 'signals' && this.signal) {
      // The route glows by itself; everything beside it steps back
      const on = new Set(this.signal.parts)
      for (let i = 0; i < atlas.man.count; i++) {
        const k = kindOf(atlas, i)
        if (on.has(i)) l.set([1, 0, 0, 0], i * 4)
        else if (k === 'nerve') l.set([1, 0, 0, 0.75], i * 4)
        else if (k === 'brain') l.set(atlas.raw(i).n === 'Precentral gyrus' ? [1, 0, 0, 0] : [0, 1, 0, 0], i * 4)
        else if (k === 'eye') l.set([0, 0, 0, 0], i * 4)
        else if (k === 'bone') l.set([0, VAULT.has(atlas.raw(i).n) ? 0 : 0.7, 0, 0], i * 4)
      }
    }
    if (s.mode === 'blood') {
      for (let i = 0; i < atlas.man.count; i++) {
        const k = atlas.system[i]
        if (this.route && (k === 'artery' || k === 'vein' || k === 'lymph') && l[i * 4 + 2] === 0) l[i * 4 + 3] = 0.72
        if (this.route) l[i * 4 + 2] = 0
        if (k === 'bone') l[i * 4 + 1] = 0.5
        if (k === 'organ' && /lung/i.test(atlas.raw(i).n)) l.set([0, 0.8, 0, 0], i * 4)
      }
    }
    this.stage.body.looks(l, snap)
    this.stage.wake()
  }

  /** Areas of bone where a muscle attaches */
  private patchesOf(e: Entity, side: Side): number[] {
    const { atlas } = this.stage
    const names = new Set(e.left.map((i) => atlas.raw(i).n))
    const out: number[] = []
    atlas.man.parts.forEach((p, i) => {
      if (p.s !== 'patch' || !names.has(p.n)) return
      if (p.x === undefined) out.push(i)
      else out.push(side === 'l' ? i : p.x)
    })
    return out
  }

  private applyQuality(q: State['quality']) {
    this.stage.setTier(q === 'fine' ? 2 : q === 'light' ? 0 : this.auto)
  }
  auto: 0 | 1 | 2 = 1

  // ---- Movement ----

  private applyMovement(now: State, was: State) {
    const m = MOVEMENTS.find((x) => x.id === now.movement)
    if (now.mode === 'move' && m) {
      const fresh = was.mode !== 'move' || was.movement !== now.movement || was.side !== now.side || was.body !== now.body
      if (!fresh) {
        this.player.setLoad(now.load)
        return
      }
      this.player.play(m, now.side, now.load)
      this.player.pause(!now.playing)
      this.frameMovement()
    } else if (was.mode === 'move') this.player.rest()
  }

  frameMovement(secs = 1.2) {
    const p = this.player
    if (!p.extent || !p.movement) return
    this.stage.goTo(p.extent, ...p.view(), { margin: 1.12, secs })
  }

  /** Movement that shows best what the selected muscle does */
  best() {
    const s = get()
    if (s.selected === null) return null
    const r = roles(this.entity(s.selected).title)[0]
    return r ? { role: r, side: sideFor(r, s.side) } : null
  }

  private slack = { of: '', length: 0 }
  /** How much shorter the muscle in hand is than before it pulls: as a share, and in metres. Null if it has no line of pull. */
  shorter(): { share: number; by: number } | null {
    const { selected, side, body } = get()
    const ids = this.stage.atlas.ids(this.entity(selected!), side)
    const length = () => {
      const l = this.player.length(ids)
      return l && l.ratio * l.rest
    }
    const now = length()
    if (now === null) return null
    const of = `${body} ${selected} ${side}`
    if (this.slack.of !== of) {
      const b = this.best()
      this.slack = { of, length: b ? this.player.through([pose(b.role.movement, 0, b.side)], length, b.role.movement.feet)[0]! : now }
    }
    return { share: 1 - now / this.slack.length, by: this.slack.length - now }
  }

  /** The joint the selected structure moves at, and the way that is under the slider */
  joint(s = get()): { joint: Joint; way: Way } | null {
    const joint = s.mode === 'explore' && s.selected !== null ? jointOf(this.stage.atlas, this.entity(s.selected)) : null
    return joint && { joint, way: joint.ways[Math.min(s.way, joint.ways.length - 1)] }
  }

  /** Muscles that turn the joint in the person's hands */
  private crew: number[] = []

  /** A muscle or a joint in the person's hands: the slider sets how far it goes, and the body follows */
  private applyHand(now: State, was: State) {
    const j = this.joint(now)
    const id = now.selected
    const crew = this.crew
    this.crew = []
    if (now.mode !== 'explore' || id === null || (j ? now.turn : now.contract) === null) {
      if (was.mode === 'explore' && (was.contract !== null || was.turn !== null) && now.mode !== 'move') this.player.rest()
    } else if (j) {
      const v = now.turn!
      const { turn, share } = turnAt(j.way, v)
      const level = Math.sqrt(share)
      const work = movers(j.way, turn, sideAt(j.way, v, now.side)).flatMap((p) => this.player.crew(p).map((i): [number, number] => [i, p.weight * level]))
      this.crew = work.map(([i]) => i)
      this.player.hold(`${j.joint.id} ${now.way} ${midline(j.way) || now.side}`, bent(j.way, v, now.side), work)
      if (now.pumping && (!was.pumping || now.way !== was.way)) this.pump = swingOf(j.way, v)
    } else {
      const b = this.best()
      const m = b?.role.movement
      const k = now.contract!
      this.player.hold(`${id} ${now.side}`, m ? pose(m, moment(m, k), b.side) : {}, this.stage.atlas.ids(this.entity(id), now.side).map((i) => [i, k]), m?.feet)
      if (was.contract === null) this.frameWork()
      if (now.pumping && !was.pumping) this.pump = Math.acos(1 - 2 * k) / Math.PI
    }
    if (crew.length !== this.crew.length || crew.some((i, k) => i !== this.crew[k])) this.draw()
  }

  /** The joint that is moving or about to: the way it turns, the side, and how far it has gone */
  turning(): { way: Way; side: Side; v: number } | null {
    const s = get()
    let way = this.joint()?.way, side = s.side
    if (s.mode === 'move' && this.player.movement) [way, side] = [wayOf(this.player.movement.id), this.player.side]
    else if (!way && s.mode === 'explore' && s.contract !== null) {
      const b = this.best()
      if (b) [way, side] = [wayOf(b.role.movement.id), b.side]
    }
    if (!way) return null
    const at = (angle: string) => this.player.angle(midline(way) ? angle : `${angle}.${side}`)
    return { way, side, v: way.read ? way.read(at) : at(way.angle) }
  }

  /** Show the whole of what a joint does. A ligament or disc stays in close-up. */
  frameJoint() {
    const j = this.joint()
    if (!j) return
    const { side, selected } = get(), { atlas } = this.stage
    const both = midline(j.way)
    let [yaw, pitch] = [(j.way.view[0] * Math.PI * (side === 'r' && !both ? -1 : 1)) / 180, (j.way.view[1] * Math.PI) / 180]
    const e = this.entity(selected!)
    const near = e.kind === 'Joint' && !e.group && e.size < 0.12
    const parts = near ? atlas.ids(e, side) : atlas.man.parts.flatMap((p, i) => (p.s !== 'bone' || !j.way.frame.includes(p.n) ? [] : both && atlas.twin[i] >= 0 ? [i, atlas.twin[i]] : [side === 'r' && atlas.twin[i] >= 0 ? atlas.twin[i] : i]))
    if (near) [yaw, pitch] = this.sight(parts, [yaw, pitch]).way
    const [lo, hi] = [least(j.way), j.way.up.to]
    const box = this.player.sweep([lo, lo / 2, 0, hi / 3, (hi * 2) / 3, hi].map((v) => bent(j.way, v, side)), parts, yaw, pitch)
    this.stage.goTo(box, yaw, pitch, near ? { margin: 2.4, least: 0.035 } : { margin: 1.1 })
  }

  /**
   * A muscle goes where its work takes the limb: the hand comes up before the fingers bend. If it would leave the
   * picture or turn out of sight, move to where the whole of its work shows.
   */
  private frameWork() {
    const b = this.best(), { selected, side } = get()
    if (!b || selected === null) return
    const e = this.entity(selected), m = b.role.movement, { stage, player } = this
    const ids = stage.atlas.ids(e, side)
    const poses = [0, 0.25, 0.5, 0.75, 1].map((k) => pose(m, moment(m, k), b.side))
    const [x, y, z, yaw, pitch, span] = stage.body.view(true)
    const [rest, ...work] = player.through([{}, poses[0], poses[2], poses[4]], () => stage.shown(ids, [[yaw, pitch]]).seen[0], m.feet)
    let to = yaw, up = pitch
    if (Math.min(...work) < 0.55 * rest) {
      // Look from all round for where it shows best even at its worst moment
      const ways: [number, number][] = [[yaw, pitch], ...round([-0.35, 0.14, 0.6, 1])]
      const seen = player.through([poses[0], poses[2], poses[4]], () => stage.shown(ids, ways).seen, m.feet)
      const worth = ways.map(([a, p], w) => {
        // Rather not far from where the person stands, nor from far above
        const near = Math.cos(a - yaw) * Math.cos(p) * Math.cos(pitch) + Math.sin(p) * Math.sin(pitch)
        return Math.min(...seen.map((s) => s[w] / Math.max(...s, 1e-9))) + 0.12 * near - 0.15 * Math.abs(p - 0.14)
      })
      ;[to, up] = ways[worth.indexOf(Math.max(...worth))]
    }
    const box = player.sweep(poses, ids, to, up, m.feet)
    if (to === yaw && up === pitch) {
      // It shows well from here. Does it stay in the picture?
      const f = stage.free(), [w, h] = [f.r - f.l, f.b - f.t], room = span / Math.min(w, h)
      const r = x * Math.cos(yaw) - z * Math.sin(yaw), u = y * Math.cos(pitch) - (x * Math.sin(yaw) + z * Math.cos(yaw)) * Math.sin(pitch)
      if (box[0] > r - w * room && box[1] < r + w * room && box[2] > u - h * room && box[3] < u + h * room) return
    }
    stage.goTo(box, to, up, { margin: e.size < 0.05 ? 2.2 : e.size > 0.3 ? 1.15 : 1.5, least: 0.035, secs: 0.9 })
  }

  // ---- Blood ----

  private applyBlood(now: State, was: State) {
    const b = this.stage.body
    if (now.mode === 'blood') {
      if (was.mode !== 'blood' || was.vessel !== now.vessel || was.body !== now.body) {
        this.route = now.vessel === null ? null : this.follow(this.entity(now.vessel), now.side)
        // The pulse shows in full only along the way to the chosen vessel
        const way: Route | null = this.route
        b.follow(Uint32Array.from(way?.parts ?? []), way ? 0.08 : 1)
        if (was.mode !== 'blood' && now.vessel === null) this.stage.home()
      }
      const pace = now.held ? 0 : now.slow ? 0.22 : 1
      const [, squeeze, relax] = phases(now.bpm)
      b.heart(squeeze.from, relax.from)
      b.vitals(true, now.bpm * pace, breathsFor(now.bpm) * pace)
      b.glow(1, 0)
    } else if (was.mode === 'blood') {
      this.route = null
      b.follow(new Uint32Array(), 1)
      b.vitals(false, now.bpm, 12)
      if (now.mode !== 'signals') b.glow(0, 0)
    }
  }

  private follow(e: Entity, side: Side): Route {
    const { atlas, ways } = this.stage
    const ids = atlas.ids(e, side)
    const lymph = atlas.carries(e) === 'lymph'
    const parts = new Set<number>(ids)
    let far: Stop[] = []
    const end = (way: Stop[]) => way.at(-1)?.metres ?? 0
    for (const id of ids) {
      const way = ways?.to(id) ?? []
      way.forEach((s) => parts.add(s.part))
      if (!far.length || end(way) > end(far)) far = way
    }
    // What the way only brushes where vessels meet is no station on it
    const run = new Map<Entity, number>()
    far.forEach(({ part, metres }, i) => {
      const x = atlas.of(part)
      if (x && x !== e && !ids.includes(part)) run.set(x, (run.get(x) ?? 0) + (far[i + 1]?.metres ?? metres) - metres)
    })
    const via = [...run].filter(([, metres]) => metres > 0.008).map(([x]) => x)
    // The nodes that lymph passes through belong to the way
    far.forEach((s) => s.nodes?.forEach((i) => parts.add(i)))
    const [yaw, pitch] = atlas.view(e, side)
    const goal = lymph ? atlas.named('Great lymphatic vessels')?.left ?? [] : atlas.entities.filter((x) => x.kind === 'Heart').flatMap((x) => x.left)
    const box = this.stage.extent([...ids, ...goal], yaw * 0.7, pitch * 0.4)
    this.stage.goTo(box, yaw * 0.7, pitch * 0.4, { margin: 1.2, least: 0.16 })
    return { parts: [...parts], metres: end(far), via, lymph }
  }

  // ---- Signals ----

  private applySignal(now: State, was: State) {
    const b = this.stage.body
    if (now.mode === 'signals') {
      if (was.mode !== 'signals' || was.target !== now.target || was.side !== now.side || was.body !== now.body) {
        this.signal = now.target === null ? null : new Signal(this.stage, this.entity(now.target), now.side)
        this.ms = 0
        this.place = 0
        this.signalPlaying = true
        if (this.signal) {
          b.glow(0, 1.5)
          this.frameSignal()
        } else {
          b.signal_all()
          b.speed(0.55)
          b.glow(0, 1)
          if (was.body === now.body) this.stage.home()
        }
      }
    } else if (was.mode === 'signals') {
      this.signal = null
      b.signal_all()
      b.speed(0.55)
      b.glow(0, 0)
      b.activate(new Float32Array(b.muscles().length))
    }
  }

  private frameSignal() {
    const { atlas } = this.stage
    const s = get()
    const e = this.entity(s.target!)
    const ids = atlas.ids(e, s.side)
    let yaw = atlas.view(e, s.side)[0] * 0.6
    if (Math.abs(yaw) < 0.25) yaw = s.side === 'l' ? 0.35 : -0.35
    const brain = atlas.named('Precentral gyrus')
    const box = this.stage.extent([...ids, ...(brain ? [...brain.left, ...brain.right] : [])], yaw, 0.04)
    this.stage.goTo(box, yaw, 0.04, { margin: 1.12, least: 0.16 })
  }

  scrubSignal(ms: number) {
    this.signalPlaying = false
    this.ms = ms
    this.stage.wake()
  }

  playSignal(p: boolean) {
    if (p && this.signal && this.ms >= this.signal.ms) this.place = this.ms = 0
    this.signalPlaying = p
    this.stage.wake()
  }

  private pulled = 0
  private place = 0
  private showSignal(dt: number): boolean {
    const g = this.signal
    if (!g) return false
    if (this.signalPlaying) {
      // Shown far slower than life, a little longer for longer nerves
      this.place += dt / (2.6 + g.metres * 1.4)
      if (this.place > 1.16) this.place = 0
      this.ms = this.place > 1 ? g.ms + (this.place - 1) * 90 : g.msAt(this.place)
    } else this.place = g.share(this.ms)
    this.stage.body.wave(g.at(this.ms))
    // The muscle answers once the command has arrived
    const x = (this.ms - g.arrival) / 28
    const pull = x <= 0 ? 0 : Math.min(1, x) ** 2 * (this.ms > g.ms ? Math.max(0, 1 - (this.ms - g.ms) / 14) : 1)
    if (pull !== this.pulled) {
      this.pulled = pull
      const s = get()
      const mine = new Set(this.stage.atlas.ids(this.entity(s.target!), s.side))
      this.stage.body.activate(Float32Array.from(this.stage.body.muscles(), (id) => (mine.has(id) ? pull : 0)))
    }
    return this.signalPlaying
  }

  // ---- Clock ----

  private tick(dt: number): boolean {
    const s = get()
    const j = s.pumping && s.turn !== null ? this.joint(s) : null
    if (j) {
      this.pump = (this.pump + dt / swingTime(j.way)) % 1
      set({ turn: swingAt(j.way, this.pump) })
      return true
    }
    if (s.mode === 'explore' && s.pumping && s.contract !== null) {
      this.pump = (this.pump + dt / 1.9) % 2
      set({ contract: (1 - Math.cos(this.pump * Math.PI)) / 2 })
      return true
    }
    if (s.mode === 'signals') return this.showSignal(dt)
    return false
  }

  // ---- Touch ----

  private tap(t: Touch) {
    const s = get(), { atlas } = this.stage
    const e = t.part >= 0 ? atlas.of(t.part) : undefined
    const side: Side = t.part >= 0 && atlas.sideOf[t.part] === 2 ? 'r' : 'l'
    if (!e) {
      if (s.mode === 'explore') clear()
      else if (s.mode === 'move') set({ solo: null })
      return
    }
    const own = s.mode === 'explore' && s.selected === null ? this.guest?.tap(t.part) ?? null : null
    if (own !== null) set({ finding: s.finding === own ? null : own })
    else if (s.mode === 'explore') select(e, { side, fly: false, there: true })
    else if (s.mode === 'move') set({ solo: s.solo === e.index ? null : e.index })
    else if (s.mode === 'blood' && atlas.carries(e)) focusVessel(e, side)
    else if (s.mode === 'signals' && e.muscle) sendSignal(e, side)
  }

  private doubleTap(t: Touch) {
    const s = get(), { atlas } = this.stage
    const e = t.part >= 0 ? atlas.of(t.part) : undefined
    if (!e) {
      if (s.mode === 'move') this.frameMovement(0.9)
      else this.stage.home(0.9)
      return
    }
    const side: Side = atlas.sideOf[t.part] === 2 ? 'r' : 'l'
    if (s.mode === 'explore') select(e, { side, there: true })
    else this.focus(e, side)
  }

  /** What was picked last that no side of the bones around it shows */
  private within: number | null = null

  /**
   * From where to look at some parts: the usual side, or if other things stand in the way there, the one from which
   * they show best. With the share of them that can be seen, of all that would show from the best side if they were alone.
   */
  private sight(parts: number[], usual: [number, number], known = true): { way: [number, number]; share: number } {
    const { stage } = this
    return stage.ahead(() => {
      const ways = [usual, ...round([-0.9, -0.35, 0.14, 0.6, 1])]
      const first = stage.shown(parts, [usual])
      if (!first.open[0] || (known && first.seen[0] > 0.6 * first.open[0])) return { way: usual, share: 1 }
      const { seen, open } = stage.shown(parts, ways), most = Math.max(...open)
      const worth = ways.map(([a, p], w) => {
        // Rather not far from the usual side, nor from far above or below
        const near = Math.cos(a - usual[0]) * Math.cos(p) * Math.cos(usual[1]) + Math.sin(p) * Math.sin(usual[1])
        return seen[w] / most + 0.1 * near - 0.1 * Math.abs(p - 0.14)
      })
      const best = worth.indexOf(Math.max(...worth))
      return { way: ways[best], share: seen[best] / most }
    })
  }

  /** Bring the camera to a structure, to where it can be seen. `glass`: what is around it may turn to glass for that. */
  focus(e: Entity, side: Side, { secs = 1.2, glass = false } = {}) {
    const { atlas } = this.stage
    // Whoever is quicker than the muscles that come on one by one gets them all
    if (this.reveal < atlas.layers) {
      this.reveal = atlas.layers
      this.draw()
    }
    const parts = atlas.ids(e, side, sheeted(get().shown)), usual = atlas.view(e, side), look = () => this.sight(parts, usual, atlas.viewed(e))
    let sight = look()
    if (glass && sight.share < 0.3 && get().around === 'solid') {
      set({ around: 'clear' })
      sight = look()
    }
    // Bones stay as they are, unless it is they that hide it
    if (glass && sight.share < 0.15 && get().around === 'clear') {
      this.within = e.index
      this.draw()
      sight = look()
    }
    const small = e.size < 0.05
    this.stage.frame(parts, ...sight.way, { margin: small ? 2.6 : e.size > 0.3 ? 1.2 : 1.7, least: 0.035, secs })
  }
}
