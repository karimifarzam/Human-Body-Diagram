// Carries out the choices in the store on the stage: what is drawn, where the camera goes, and what moves.
import { compose, kindOf, type Scene } from './body/looks.ts'
import type { Entity, Side } from './body/atlas.ts'
import type { Stage, Touch } from './body/stage.ts'
import { PACK, systemInfo } from './body/systems.ts'
import { breathsFor, PULSE_SPEED } from './flow/heart.ts'
import { Signal } from './flow/signal.ts'
import { MOVEMENTS } from './move/library.ts'
import { Player } from './move/player.ts'
import { roles, sideFor } from './move/roles.ts'
import { BLANK, get, set, watch, type State } from './store.ts'
import { clear, focusVessel, select, sendSignal } from './actions.ts'

export const ORIGIN = 0xd8483a
export const INSERTION = 0x4f79e4

/** Bones lifted away to show the brain */
const VAULT = new Set(['Frontal bone', 'Parietal bone', 'Occipital bone', 'Temporal bone', 'Sphenoid', 'Sphenoid bone', 'Ethmoid', 'Ethmoid bone'])

export class Director {
  readonly player: Player
  readonly stage: Stage
  signal: Signal | null = null
  /** milliseconds into the followed signal */
  ms = 0
  signalPlaying = true
  /** parts from the heart to the followed vessel, with distances in metres */
  route: { parts: number[]; metres: number } | null = null
  /** origin and insertion of the selected muscle in the body, for the labels */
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
  async open(progress: (share: number) => void, view?: Float32Array) {
    const s = this.stage
    if (view) this.look(view)
    else this.stage.home(0, 0.5, 0.04)
    this.draw(true)
    const first: [string, number][] = [['bone', 0], ['joint', 0], ['muscle', 0]]
    const total = first.reduce((n, [k, l]) => n + s.bytes(k, l), 0)
    let got = 0
    const count = (n: number) => progress(Math.min(1, (got += n) / total))
    await Promise.all(first.slice(0, 2).map(([k, l]) => s.fetch(k, l, count)))
    await s.fetch('muscle', 0, count)
    // Muscles wrap the skeleton from the deepest layer outward
    const calm = !!view || matchMedia('(prefers-reduced-motion: reduce)').matches
    const layers = s.atlas.layers
    if (calm) this.reveal = layers
    else for (let i = 1; i <= layers; i++) setTimeout(() => {
      this.reveal = i
      this.draw()
    }, i * 170)
    this.draw()
    set({ loaded: 2 })
    await Promise.all([s.fetch('brain', 0), s.fetchLines(), ...['heart', 'organ', 'skin', 'lymph', 'patch', 'fascia', 'artery', 'vein', 'nerve'].map((k) => s.fetch(k, 0))])
    if (s.gone) return
    if (view) {
      this.update(get(), { ...BLANK, theme: get().theme, quality: get().quality })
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
    if (s.selected !== null) this.entity(s.selected).left.forEach((i) => keys.add(this.stage.atlas.system[i]))
    if (s.mode === 'explore') s.shown.flatMap((k) => systemInfo(k).solid).forEach((k) => keys.add(PACK[k] ?? k))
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
    if (changed('mode', 'movement', 'side', 'load')) this.applyMovement(now, was)
    if (changed('playing', 'speed')) {
      this.player.speed = now.speed
      if (changed('playing')) this.player.pause(!now.playing)
    }
    if (changed('mode', 'contract', 'selected', 'side', 'pumping')) this.applyContraction(now, was)
    if (changed('mode', 'bpm', 'slow', 'vessel')) this.applyBlood(now, was)
    if (changed('mode', 'target', 'side')) this.applySignal(now, was)
    if (changed('mode', 'shown', 'peel', 'fascia', 'selected', 'side', 'around', 'movement', 'solo', 'vessel', 'target')) this.draw()
    if (changed('mode', 'shown', 'selected')) this.wanted()
    this.stage.wake()
  }

  /** Work out how every structure is drawn */
  draw(snap = false) {
    if (this.stage.gone) return
    const s = get(), { atlas } = this.stage
    const scene: Scene = { shown: s.shown, peel: s.peel, fascia: s.fascia, focus: [], cast: [], around: s.around, reveal: this.reveal, firm: [], patches: [] }
    if (s.mode === 'explore' && s.selected !== null) {
      const e = this.entity(s.selected)
      scene.focus = atlas.ids(e, s.side)
      const deep = e.kind === 'Bone' || e.kind === 'Joint'
      if (!deep) scene.firm = ['bone', 'joint']
      if (e.kind === 'Organ' || e.kind === 'Heart' || e.kind === 'Brain and senses') scene.firm = []
      if (e.muscle && s.around !== 'solid') scene.patches = this.patchesOf(e, s.side)
    }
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
      scene.shown = ['vessel']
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
        if (this.route && (k === 'artery' || k === 'vein') && l[i * 4 + 2] === 0) l[i * 4 + 3] = 0.72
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
      const fresh = was.mode !== 'move' || was.movement !== now.movement || was.side !== now.side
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

  private applyContraction(now: State, was: State) {
    const on = now.mode === 'explore' && now.contract !== null && now.selected !== null
    const before = was.mode === 'explore' && was.contract !== null
    if (!on) {
      if (before && now.mode !== 'move') this.player.rest()
      return
    }
    const b = this.best()
    this.player.hold(b?.role.movement ?? null, b?.side ?? now.side, now.contract!, this.stage.atlas.ids(this.entity(now.selected!), now.side))
    if (now.pumping && !was.pumping) this.pump = Math.acos(1 - 2 * now.contract!) / Math.PI
  }

  // ---- Blood ----

  private applyBlood(now: State, was: State) {
    const b = this.stage.body
    if (now.mode === 'blood') {
      if (was.mode !== 'blood' || was.vessel !== now.vessel) {
        this.route = now.vessel === null ? null : this.follow(this.entity(now.vessel), now.side)
        // The pulse shows in full only along the way to the chosen vessel
        const way: { parts: number[] } | null = this.route
        b.follow(Uint32Array.from(way?.parts ?? []), way ? 0.08 : 1)
        if (was.mode !== 'blood' && now.vessel === null) this.stage.home()
      }
      const slow = now.slow ? 0.22 : 1
      b.vitals(true, now.bpm * slow, breathsFor(now.bpm) * slow)
      b.glow(1, 0)
      // Pulses are shown slowed, or the eye could not follow them
      b.speed((PULSE_SPEED / 14) * (0.55 + now.bpm / 150) * slow, 0)
    } else if (was.mode === 'blood') {
      this.route = null
      b.follow(new Uint32Array(), 1)
      b.vitals(false, now.bpm, 12)
      if (now.mode !== 'signals') b.glow(0, 0)
    }
  }

  private follow(e: Entity, side: Side): { parts: number[]; metres: number } {
    const { atlas, body } = this.stage
    const ids = atlas.ids(e, side)
    const goal = ids[0]
    const pts = body.route(goal)
    const parts = new Set<number>(ids)
    for (let i = 4; i < pts.length; i += 5) parts.add(pts[i])
    const [yaw, pitch] = atlas.view(e, side)
    const box = body.extent(Uint32Array.from([...ids, ...atlas.entities.filter((x) => x.kind === 'Heart').flatMap((x) => x.left)]), yaw * 0.7, pitch * 0.4)
    this.stage.goTo(box, yaw * 0.7, pitch * 0.4, { margin: 1.2, least: 0.16 })
    return { parts: [...parts], metres: pts.length ? pts[pts.length - 2] : 0 }
  }

  // ---- Signals ----

  private applySignal(now: State, was: State) {
    const b = this.stage.body
    if (now.mode === 'signals') {
      if (was.mode !== 'signals' || was.target !== now.target || was.side !== now.side) {
        this.signal = now.target === null ? null : new Signal(this.stage, this.entity(now.target), now.side)
        this.ms = 0
        this.place = 0
        this.signalPlaying = true
        if (this.signal) {
          b.glow(0, 1.5)
          this.frameSignal()
        } else {
          b.signal_all()
          b.speed(0, 0.55)
          b.glow(0, 1)
          this.stage.home()
        }
      }
    } else if (was.mode === 'signals') {
      this.signal = null
      b.signal_all()
      b.speed(0, 0.55)
      b.glow(0, 0)
      b.activate(new Float32Array(b.muscles().length))
    }
  }

  private frameSignal() {
    const { atlas, body } = this.stage
    const s = get()
    const e = this.entity(s.target!)
    const ids = atlas.ids(e, s.side)
    let yaw = atlas.view(e, s.side)[0] * 0.6
    if (Math.abs(yaw) < 0.25) yaw = s.side === 'l' ? 0.35 : -0.35
    const brain = atlas.named('Precentral gyrus')
    const box = body.extent(Uint32Array.from([...ids, ...(brain ? [...brain.left, ...brain.right] : [])]), yaw, 0.04)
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
    if (s.mode === 'explore') select(e, { side, fly: false })
    else if (s.mode === 'move') set({ solo: s.solo === e.index ? null : e.index })
    else if (s.mode === 'blood' && (e.kind === 'Artery' || e.kind === 'Vein')) focusVessel(e, side)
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
    if (s.mode === 'explore') select(e, { side, fly: true })
    else this.focus(e, side)
  }

  /** Bring the camera to a structure, from where it is seen best */
  focus(e: Entity, side: Side, secs = 1.2) {
    const { atlas } = this.stage
    const [yaw, pitch] = atlas.view(e, side)
    const small = e.size < 0.05
    this.stage.frame(atlas.ids(e, side), yaw, pitch, { margin: small ? 2.6 : e.size > 0.3 ? 1.2 : 1.7, least: 0.035, secs })
  }
}
