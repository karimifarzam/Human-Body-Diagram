// Plays movements on the body: joint angles, muscle effort, and what every muscle does meanwhile.
import type { Atlas, Entity, Side } from '../body/atlas.ts'
import type { Stage } from '../body/stage.ts'
import type { Movement } from './library.ts'
import type { Pose } from './pose.ts'
import { cast, effort, pose, progress, type Load, type Part } from './run.ts'
import { UNITS } from './units.ts'

export const STEPS = 48

/** One line of the muscle score */
export interface Row {
  part: Part
  entity: Entity
  title: string
  ids: number[]
  /** whether it gets a line of its own; the twin of a muscle that does the same on both sides does not */
  listed: boolean
  /** works on the side opposite the moving one */
  across: boolean
  /** effort over the cycle, STEPS + 1 values from 0 to 1 */
  effort: Float32Array
  /** length over the cycle relative to rest */
  length: Float32Array
  /** what the muscle does at each step: -1 shortens, 1 lengthens, 0 keeps its length */
  way: Int8Array
}

export type Doing = 'Shortening' | 'Lengthening' | 'Holding' | 'Resting' | 'Stretching'

const smooth = (x: number) => x * x * (3 - 2 * x)

export class Player {
  movement: Movement | null = null
  side: Side = 'l'
  load: Load = 'light'
  speed = 1
  playing = false
  /** place in the cycle, 0 to 1 */
  t = 0
  rows: Row[] = []
  /** box around the moving parts over the whole cycle, for the camera */
  extent: Float32Array | null = null
  /** a pose and the effort of some muscles, driven by hand. `what` changes when another control takes over. */
  private byHand: { what: string; pose: Pose; work: [part: number, level: number][]; feet: number } | null = null

  private stage: Stage
  /** the body that the rows are about */
  private of: Atlas | null = null
  private index = new Map<number, number>()
  private angles: Float32Array
  private from: Float32Array
  private blend = 1
  private feet = 0
  private active: Float32Array
  private wasActive: Float32Array
  private dirty = false

  constructor(stage: Stage) {
    this.stage = stage
    stage.body.muscles().forEach((id, k) => this.index.set(id, k))
    this.angles = new Float32Array(stage.dofs.size)
    this.from = new Float32Array(stage.dofs.size)
    this.active = new Float32Array(this.index.size)
    this.wasActive = new Float32Array(this.index.size)
    stage.tickers.add((dt) => this.tick(dt))
    stage.arrive = () => this.arrive()
  }

  // ---- Commands ----

  play(m: Movement, side: Side, load: Load) {
    const same = m === this.movement && side === this.side && !this.byHand, { atlas } = this.stage
    this.byHand = null
    this.load = load
    if (!same) {
      this.movement = m
      this.side = side
      this.t = 0
      this.ease()
    }
    if (!same || atlas !== this.of) this.stage.ahead(() => this.sample())
    else this.efforts()
    this.of = atlas
    this.playing = true
    this.dirty = true
    this.stage.wake()
  }

  setLoad(load: Load) {
    this.load = load
    this.efforts()
    this.dirty = true
    this.stage.wake()
  }

  scrub(t: number) {
    this.playing = false
    this.t = Math.min(0.9999, Math.max(0, t))
    this.dirty = true
    this.stage.wake()
  }

  pause(p: boolean) {
    this.playing = !p
    this.stage.wake()
  }

  /** Take the body to a pose, with joint angles by engine name, while some muscles pull */
  hold(what: string, pose: Pose, work: [part: number, level: number][], feet = 0) {
    if (this.byHand?.what !== what) this.ease()
    this.movement = null
    this.playing = false
    this.rows = []
    this.byHand = { what, pose, work, feet }
    this.dirty = true
    this.stage.wake()
  }

  /** Back to standing at ease */
  rest() {
    if (!this.movement && !this.byHand) return
    this.movement = null
    this.byHand = null
    this.playing = false
    this.rows = []
    this.ease()
    this.dirty = true
    this.stage.wake()
  }

  /** Stand where the body is going, so that the camera is aimed at that and not at where things are in passing */
  private arrive(): () => void {
    // A movement goes on and on, and brings its own box for the camera
    if (this.movement || (this.blend >= 1 && !this.dirty)) return () => {}
    const { body } = this.stage
    body.pose(this.target(this.byHand?.pose ?? {}, new Float32Array(this.angles.length)), this.byHand?.feet ?? 0)
    return () => body.pose(this.angles, this.feet)
  }

  // ---- Reading ----

  /** Length of a muscle now, relative to rest, and its resting length in metres; null if it has no line of pull */
  length(ids: number[]): { ratio: number; rest: number } | null {
    const all = this.stage.body.stretch()
    let now = 0, rest = 0, n = 0
    for (const i of ids) {
      const k = this.index.get(i)
      if (k === undefined) continue
      const r = this.stage.body.rest_length(k)
      now += all[k] * r
      rest += r
      n++
    }
    return n ? { ratio: now / rest, rest: rest / n } : null
  }

  /** A joint angle in the present pose, by its name in the rig */
  angle(name: string): number {
    const i = this.stage.dofs.get(name)
    return i === undefined ? 0 : this.angles[i]
  }

  /** Muscle parts that carry out a job in a movement */
  crew(p: Part): number[] {
    const { atlas } = this.stage
    const names = UNITS[p.unit]
    if (!names) {
      const e = atlas.named(p.unit)
      return e ? atlas.ids(e, p.side) : []
    }
    const e = atlas.of(atlas.man.parts.findIndex((x) => x.s === 'muscle' && x.n === names[0]))
    return e ? atlas.ids(e, p.side).filter((i) => names.includes(atlas.raw(i).n)) : []
  }

  effortOf(r: Row): number {
    return this.movement ? effort(this.movement, r.part, this.t, this.load) : 0
  }

  doing(r: Row, t = this.t): Doing {
    const e = this.movement ? effort(this.movement, r.part, t, this.load) : 0
    const way = r.way[Math.min(STEPS, Math.max(0, Math.round(t * STEPS)))]
    if (r.part.role === 'yield' || e < 0.04) return way > 0 ? 'Stretching' : 'Resting'
    return way === 0 ? 'Holding' : way < 0 ? 'Shortening' : 'Lengthening'
  }

  // ---- Workings ----

  private ease() {
    this.from.set(this.angles)
    this.wasActive.set(this.active)
    this.blend = 0
  }

  private target(p: Pose, out: Float32Array) {
    out.fill(0)
    for (const name in p) {
      const i = this.stage.dofs.get(name)
      if (i !== undefined) out[i] = p[name]
    }
    return out
  }

  /** Run through the cycle once, unseen, to learn how long each muscle gets */
  private sample() {
    const m = this.movement!
    const { atlas, body } = this.stage
    this.rows = []
    for (const part of cast(m, this.side)) {
      const ids = this.crew(part)
      const entity = ids.length ? atlas.of(ids[0]) : undefined
      if (!entity) continue
      const across = part.side !== this.side && (m.sides === 'one' || !!m.across?.[part.unit])
      const midline = !atlas.paired(entity)
      if (midline && part.side !== this.side) continue
      this.rows.push({ part, entity, title: part.unit, ids, listed: across || part.side === this.side, across, effort: new Float32Array(STEPS + 1), length: new Float32Array(STEPS + 1).fill(1), way: new Int8Array(STEPS + 1) })
    }
    const [yaw, pitch] = this.view()
    const frame: number[] = []
    atlas.man.parts.forEach((p, i) => {
      if (!m.frame.includes(p.n)) return
      if (m.sides !== 'one' || this.side === 'l' || atlas.twin[i] < 0) frame.push(i)
      if (atlas.twin[i] >= 0 && atlas.twin[i] !== i && (m.sides !== 'one' || this.side === 'r')) frame.push(atlas.twin[i])
    })
    const parts = Uint32Array.from(frame)
    const box = [1e9, -1e9, 1e9, -1e9, 1e9, -1e9]
    const angles = new Float32Array(this.angles.length)
    for (let i = 0; i <= STEPS; i++) {
      this.target(pose(m, i / STEPS, this.side), angles)
      body.pose(angles, m.feet ?? 0)
      const all = body.stretch()
      for (const r of this.rows) {
        let now = 0, rest = 0
        for (const id of r.ids) {
          const k = this.index.get(id)
          if (k === undefined) continue
          const l = body.rest_length(k)
          now += all[k] * l
          rest += l
        }
        r.length[i] = rest ? now / rest : 1
      }
      if (i % 4 === 0) body.extent(parts, yaw, pitch).forEach((v, k) => (box[k] = k % 2 ? Math.max(box[k], v) : Math.min(box[k], v)))
    }
    for (const r of this.rows) this.direct(m, r)
    this.extent = Float32Array.from(box)
    body.pose(this.angles, this.feet)
    this.efforts()
  }

  /**
   * Whether a muscle shortens or lengthens. Over a repetition only the net change counts: the measured
   * path wobbles by a few millimetres, which must not read as a change of job. Walking is judged moment by moment.
   */
  private direct(m: Movement, r: Row) {
    if (m.cycle) {
      for (let i = 0; i <= STEPS; i++) {
        const rate = ((at(r.length, i + 1.5) - at(r.length, i - 1.5)) / 3) * STEPS
        r.way[i] = Math.abs(rate) < 0.1 ? 0 : rate < 0 ? -1 : 1
      }
      return
    }
    const net = at(r.length, 0.48 * STEPS) - r.length[0]
    const sign = Math.abs(net) < 0.02 ? 0 : Math.sign(net)
    for (let i = 0; i <= STEPS; i++) {
      const s = progress(m, Math.min(0.9999, i / STEPS)).stage
      r.way[i] = s === 'lift' ? sign : s === 'lower' ? -sign : 0
    }
  }

  /** Look at the body in a series of poses, unseen. `feet`: which of them stay on the ground. */
  through<T>(poses: Pose[], look: () => T, feet = 0): T[] {
    const { body } = this.stage, angles = new Float32Array(this.angles.length)
    return this.stage.ahead(() => {
      const all = poses.map((p) => {
        body.pose(this.target(p, angles), feet)
        return look()
      })
      body.pose(this.angles, this.feet)
      return all
    })
  }

  /** Box around some parts over a series of poses, for the camera */
  sweep(poses: Pose[], parts: number[], yaw: number, pitch: number, feet = 0): Float32Array {
    const ids = Uint32Array.from(parts)
    return this.through(poses, () => this.stage.body.extent(ids, yaw, pitch), feet).reduce((a, b) => a.map((v, k) => (k % 2 ? Math.max(v, b[k]) : Math.min(v, b[k]))))
  }

  /** Direction to watch the current movement from, mirrored for the right side */
  view(): [number, number] {
    const m = this.movement!
    const yaw = (m.view[0] * Math.PI) / 180, pitch = (m.view[1] * Math.PI) / 180
    return [this.side === 'r' && m.sides !== 'both' ? -yaw : yaw, pitch]
  }

  private efforts() {
    if (!this.movement) return
    for (const r of this.rows) for (let i = 0; i <= STEPS; i++) r.effort[i] = effort(this.movement, r.part, Math.min(0.99999, i / STEPS), this.load)
  }

  private tick(dt: number): boolean {
    const m = this.movement
    if (this.playing && m) {
      this.t = (this.t + (dt * this.speed) / (m.seconds ?? 4)) % 1
      this.dirty = true
    }
    const easing = this.blend < 1
    if (!this.dirty && !easing) return false
    this.dirty = false
    const goal = this.target(this.byHand?.pose ?? (m ? pose(m, this.t, this.side) : {}), new Float32Array(this.angles.length))
    const active = new Float32Array(this.active.length)
    if (this.byHand) for (const [i, level] of this.byHand.work) this.drive(active, i, level)
    else for (const r of this.rows) {
      const e = this.effortOf(r)
      for (const i of r.ids) this.drive(active, i, e)
    }
    if (easing) {
      this.blend = Math.min(1, this.blend + dt / 0.55)
      const k = smooth(this.blend)
      for (let i = 0; i < goal.length; i++) goal[i] = this.from[i] + (goal[i] - this.from[i]) * k
      for (let i = 0; i < active.length; i++) active[i] = this.wasActive[i] + (active[i] - this.wasActive[i]) * k
    }
    this.angles = goal
    this.active = active
    // The feet stay down until the body has come back to rest
    if (m || this.byHand) this.feet = this.byHand?.feet ?? m?.feet ?? 0
    else if (this.blend >= 1) this.feet = 0
    this.stage.body.pose(goal, this.feet)
    this.stage.body.activate(active)
    return true
  }

  private drive(out: Float32Array, part: number, level: number) {
    const k = this.index.get(part)
    if (k !== undefined) out[k] = level
  }
}

/** Value of a sampled cycle at a fractional step, wrapping round */
export function at(curve: Float32Array, x: number): number {
  const n = curve.length - 1
  x = ((x % n) + n) % n
  const i = Math.floor(x)
  return curve[i] + (curve[i + 1] - curve[i]) * (x - i)
}
