// How a report is drawn: what it names in the colour of what becomes of it, on a body turned to glass.
import type { Sex } from '../body/atlas.ts'
import type { Scene } from '../body/looks.ts'
import { HOME, type System } from '../body/systems.ts'
import type { Director, Guest } from '../director.ts'
import { get } from '../store.ts'
import type { Drained } from './drain.ts'
import { STATES, type Case, type Fate } from './format.ts'
import { middle, patches, type Item } from './resolve.ts'

type Vec = [number, number, number]

/** A report that is on show */
export interface Report {
  case: Case
  /** the body that its items belong to */
  body: Sex
  items: Item[]
  /** what it names and the body does not have */
  missing: string[]
  /** what runs through the nodes that are removed */
  drained: Drained | null
  /** the part of the address that holds it */
  link: string
}

/** None of these is a colour that anatomy uses, so nobody takes a node on its way out for an artery */
export const COLOUR: Record<Exclude<Fate, 'landmark'>, number> = { removed: 0xff3e72, repaired: 0x1fb8b0, affected: 0xff8a1f, risk: 0x8f6cf5 }
/** Bone or organ where something was taken away */
const GONE = 0x2c2422

/** Networks: what belongs to one says little without the rest of it, which stays as a faint drawing */
const NETS = ['lymph', 'artery', 'vein', 'nerve']
const FRAME = ['bone', 'joint', 'muscle']
/** How solid something is that a finding shows through, the rest of a network, and what is gone */
const THIN = 0.42, NET = 0.3, TRACE = 0.13
/** The same for fat around a gland that the report speaks of */
const VEIL = 0.16
/** Glass around a report is thinner than elsewhere, because it is seen from nearby */
const GLASS = 0.6

const rgb = (hex: number): Vec => [(hex >> 16) / 255, ((hex >> 8) & 255) / 255, (hex & 255) / 255]
const kinds = (d: Director, items: Item[]) => new Set(items.flatMap((i) => d.stage.atlas.flesh(i.parts).map((p) => d.stage.atlas.system[p])))

/** What the case is about, rather than what stands around it */
const main = (items: Item[]) => {
  const m = items.filter((i) => i.state !== 'risk' && i.state !== 'landmark')
  return m.length ? m : items
}

/** The systems to show around it */
export function around(d: Director, items: Item[]): System[] {
  const k = kinds(d, main(items))
  const homes = [...new Set([...k].map((s) => HOME[s]))].filter((s) => s !== undefined)
  // Skin gives the outline of the body; bones do the same for what is attached to them
  const only = [...k].every((s) => FRAME.includes(s))
  return only ? homes.includes('muscle') ? ['muscle'] : homes.includes('bone') ? ['bone'] : homes : [...new Set<System>(['skin', ...homes])]
}

interface Bead { item: Item; at: Vec; r: number; on: number }

export class ReportScene implements Guest {
  readonly report: Report
  readonly d: Director
  private tinted: number[] = []
  /** what each part of the case is drawn as; the first of the states wins */
  private of = new Map<number, Item>()
  private beads: Bead[] = []
  /** drawn thin: a finding lies inside or behind */
  private thin = new Set<number>()
  private veil = new Set<number>()
  /** where the label of each item points: on the part itself, in the body at rest */
  private pins: { part: number; at: Vec }[]

  constructor(d: Director, report: Report) {
    this.d = d
    this.report = report
    const { atlas, body } = d.stage
    const order = [...report.items].sort((a, b) => STATES.indexOf(a.state) - STATES.indexOf(b.state))
    for (const i of order) for (const p of i.parts) {
      const was = this.of.get(p)
      // What fills a whole part says more than a spot on it
      if (!was || ((was.spot || was.size) && !i.spot && !i.size)) this.of.set(p, i)
    }
    for (const { parts } of report.items) {
      const flesh = new Set(atlas.flesh(parts))
      parts.forEach((p) => flesh.has(p) || this.veil.add(p))
    }
    for (const item of report.items) if (item.size && this.beads.length < 8) {
      for (const parts of item.side === 'both' ? [item.parts.filter((p) => atlas.sideOf[p] !== 2), item.parts.filter((p) => atlas.sideOf[p] === 2)] : [item.parts]) {
        if (!parts.length || this.beads.length > 7) continue
        const { part, at } = middle(atlas, { ...item, parts }), r = item.size / 200
        let [x, y, z, inside] = body.seat(part, ...at, r)
        const [yaw, pitch] = atlas.view(item.entity, atlas.sideOf[part] === 2 ? 'r' : 'l'), b = atlas.box(part)
        const out: Vec = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)]
        // In a wall that goes all the way round, the side towards the viewer will do if none is given
        if (!inside && !item.spot && atlas.system[part] === 'organ') [x, y, z, inside] = body.seat(part, at[0] + out[0] * b[3], at[1] + out[1] * b[4], at[2] + out[2] * b[5], r)
        // Under the skin rather than on it, and the skin stays clear
        if (atlas.system[part] === 'skin') {
          [x, y, z] = [x - out[0] * (r + 0.004), y - out[1] * (r + 0.004), z - out[2] * (r + 0.004)]
          parts.forEach((p) => this.of.get(p) === item && this.of.delete(p))
        }
        this.beads.push({ item, at: [x, y, z], r, on: part })
        if (inside > 0 || parts.some((p) => this.veil.has(p))) parts.forEach((p) => this.thin.add(p))
      }
    }
    // What is only there for orientation must not hide what the report is about
    const about = main(report.items).filter((i) => i.state !== 'landmark').flatMap((i) => i.parts.map((p) => atlas.room(p)))
    for (const [p, i] of this.of) {
      const b = atlas.room(p)
      if (i.state === 'landmark' && !NETS.includes(atlas.system[p]) && about.some((a) => [0, 1, 2].every((k) => Math.abs(a[k] - b[k]) < b[k + 3] + a[k + 3] * 0.4))) this.thin.add(p)
    }
    this.pins = report.items.map((i) => {
      const bead = this.beads.find((b) => b.item === i)
      if (bead) return { part: bead.on, at: bead.at }
      const own = i.side === 'both' ? i.parts.filter((p) => atlas.sideOf[p] !== 2) : i.parts
      if (i.spot) {
        const { part, at } = middle(atlas, { ...i, parts: own }), [x, y, z] = body.seat(part, ...at, 0)
        return { part, at: [x, y, z] }
      }
      // The middle of a curved vessel or of a group lies beside it, so take the nearest point that is on it
      const boxes = own.map((p) => ({ p, b: atlas.room(p), w: 0 }))
      let all = 0
      const mid: Vec = [0, 0, 0]
      for (const x of boxes) {
        x.w = Math.hypot(x.b[3], x.b[4], x.b[5]) + 0.002
        all += x.w
        mid.forEach((_, k) => (mid[k] += x.b[k] * x.w))
      }
      mid.forEach((v, k) => (mid[k] = v / all))
      const off = ({ b }: { b: number[] }) => Math.hypot(...[0, 1, 2].map((k) => Math.max(0, Math.abs(mid[k] - b[k]) - b[k + 3])))
      const { p, b } = boxes.reduce((a, c) => (off(c) < off(a) || (off(c) === off(a) && c.w > a.w) ? c : a))
      const box = atlas.box(p), near = [0, 1, 2].map((k) => box[k] + box[k + 3] * Math.max(-1, Math.min(1, (mid[k] - b[k]) / (b[k + 3] || 1)))) as Vec
      const [x, y, z] = body.seat(p, ...near, 0)
      return { part: p, at: [x, y, z] }
    })
    this.colours()
  }

  /** Coloured only in the view where the report is told */
  private get on() {
    return get().mode === 'explore'
  }

  private gone = (i: Item) => i.state === 'removed' && get().after

  /** Colours, spots and balls. Call when before turns to after, or the view changes. */
  colours() {
    const { body, atlas } = this.d.stage
    this.tinted.forEach((p) => body.untint(p))
    this.tinted = []
    const { after } = get()
    if (!this.on) {
      body.marks(new Float32Array())
      body.beads(new Float32Array())
      return
    }
    const tint = (p: number, c: number) => {
      body.tint(p, c)
      this.tinted.push(p)
    }
    if (after) this.report.drained?.parts.forEach((p) => tint(p, COLOUR.affected))
    for (const [p, i] of this.of) if (i.state !== 'landmark' && !i.spot && !i.size) tint(p, COLOUR[i.state])
    const marks = this.report.items.flatMap((i) => (i.state === 'landmark' || i.size || !i.spot ? [] : patches(atlas, i).map((m) => [...m.at, m.r, ...m.dir, m.part, ...rgb(this.gone(i) ? GONE : COLOUR[i.state as keyof typeof COLOUR]), 0.0015])))
    // Whatever is removed is drawn last, over the rest
    body.marks(Float32Array.from(marks.reverse().flat()))
    body.beads(Float32Array.from(this.beads.filter((b) => !this.gone(b.item)).flatMap((b) => {
      const colour = rgb(b.item.state === 'landmark' ? 0xd8d2c8 : COLOUR[b.item.state]), host = this.of.get(b.on)
      // It has to stand out from an organ that meets the same fate
      return [...b.at, b.r, b.on, ...(host && host !== b.item && host.state === b.item.state ? colour.map((v) => v * 0.45) : colour)]
    })))
  }

  scene(s: Scene) {
    const { items, drained } = this.report
    const k = kinds(this.d, main(items))
    s.cast = [...s.cast, ...this.of.keys(), ...(drained?.parts ?? [])]
    s.firm = [...s.firm, ...NETS.filter((n) => k.has(n))]
    if (items.some((i) => /coronary|circumflex branch|interventricular/i.test(i.entity.name))) s.firm.push('heart')
    if ([...kinds(this.d, items)].every((x) => FRAME.includes(x))) s.firm.push('bone', 'joint')
  }

  /** Four numbers for each part, as `compose` left them */
  paint(l: Float32Array) {
    const { finding, selected } = get(), { atlas } = this.d.stage
    const cast = new Set([...this.of.keys(), ...(this.report.drained?.parts ?? [])])
    for (let p = 0; p < atlas.man.count; p++) {
      if (cast.has(p) || l[p * 4 + 2]) continue
      if (l[p * 4 + 3] > 0 && NETS.includes(atlas.system[p])) l[p * 4] = NET
      l[p * 4 + 1] *= GLASS
    }
    // The rest of an organ stays when a piece of it is spoken of
    const cut = new Set([...this.of.keys()].filter((p) => atlas.raw(p).z).map((p) => atlas.owner[p]))
    if (cut.size) for (let p = 0; p < atlas.man.count; p++) if (!cast.has(p) && cut.has(atlas.owner[p])) l.set([1, 0, l[p * 4 + 2], 0], p * 4)
    const chosen = selected === null ? null : new Set(atlas.ids(atlas.entities[selected], 'both'))
    for (const [p, i] of this.of) {
      const held = finding !== null && !!this.report.items[finding]?.parts.includes(p)
      const gone = this.gone(i) && !i.spot && !i.size && !chosen?.has(p)
      const solid = gone ? (held ? 0.3 : TRACE) : this.veil.has(p) ? VEIL : this.thin.has(p) ? (held && !this.report.items[finding!].size ? 0.75 : THIN) : 1
      // An outline needs a firm edge
      l.set([solid, 0, solid > 0.5 && (held || l[p * 4 + 2]) ? 1 : 0, 0], p * 4)
    }
  }

  /** The finding that a part belongs to */
  tap(part: number): number | null {
    return this.of.get(part)?.n ?? null
  }

  /** Where the label of an item points, in the present pose */
  anchor(i: Item): Vec {
    const { part, at } = this.pins[i.n]
    return [...this.d.stage.body.place(part, ...at)] as Vec
  }

  /** Where to look from to see an item: its own best side, and the side that the report speaks of */
  private view(i: Item): Vec {
    const { atlas } = this.d.stage
    const [yaw, pitch] = atlas.view(i.entity, i.side ?? 'both')
    const out: Vec = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)]
    if (i.spot && 'toward' in i.spot && i.spot.toward[0] ** 2 + i.spot.toward[2] ** 2 > 0) {
      const [x, y, z] = i.spot.toward, l = Math.hypot(x, y, z)
      const way = i.side === 'r' ? -1 : i.side === 'both' ? 0 : 1
      return [out[0] * 0.3 + (x * way) / l, out[1] * 0.3 + (y / l) * 0.5, out[2] * 0.3 + z / l]
    }
    return out
  }

  /** Bring everything the case is about into view, or one item of it */
  frame(only?: Item, secs = 1.3) {
    const { atlas, body } = this.d.stage
    const items = only ? [only] : main(this.report.items)
    const look: Vec = [0, 0, 0]
    for (const i of only ? items : this.report.items) {
      const w = items.includes(i) ? 1 : 0.2
      this.view(i).forEach((v, k) => (look[k] += v * w))
    }
    const far = Math.hypot(...look)
    const yaw = far < 0.2 ? 0.35 : Math.atan2(look[0], look[2]), pitch = far < 0.2 ? 0.04 : Math.max(-0.3, Math.min(0.35, Math.asin(look[1] / far)))
    // Right, up and towards the camera
    const b: Vec = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)]
    const r: Vec = [Math.cos(yaw), 0, -Math.sin(yaw)], u: Vec = [b[1] * r[2] - b[2] * r[1], b[2] * r[0] - b[0] * r[2], b[0] * r[1] - b[1] * r[0]]
    const box = [1e9, -1e9, 1e9, -1e9, 1e9, -1e9]
    const add = (e: ArrayLike<number>) => {
      for (let k = 0; k < 6; k += 2) {
        box[k] = Math.min(box[k], e[k])
        box[k + 1] = Math.max(box[k + 1], e[k + 1])
      }
    }
    const ball = (p: ArrayLike<number>, size: number) => add([r, u, b].flatMap((a) => {
      const x = a[0] * p[0] + a[1] * p[1] + a[2] * p[2]
      return [x - size, x + size]
    }))
    this.d.stage.ahead(() => items.forEach((i) => {
      const spots = i.spot ? patches(atlas, i) : []
      if (i.size) this.beads.filter((x) => x.item === i).forEach((x) => ball(body.place(x.on, ...x.at), Math.max(0.03, x.r * 3)))
      // A named place on a long bone is what to look at, not the bone
      else if (spots.length && spots.every((s) => s.r)) for (const s of spots) {
        const flip = atlas.source[s.part] === s.part ? 1 : -1
        ball(body.place(s.part, s.at[0] * flip, s.at[1], s.at[2]), s.r * 1.6)
      }
      else add(body.extent(Uint32Array.from(i.parts), yaw, pitch))
    }))
    this.d.stage.goTo(Float32Array.from(box), yaw, pitch, { margin: only ? 1.7 : 1.5, least: only ? 0.07 : 0.1, secs })
  }

  close() {
    const { body } = this.d.stage
    this.tinted.forEach((p) => body.untint(p))
    body.marks(new Float32Array())
    body.beads(new Float32Array())
  }
}
