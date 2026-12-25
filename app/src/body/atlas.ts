// The structures of the body as the interface sees them: readable names, sides, layers.
import { UNITS } from '../move/units.ts'

export type Side = 'l' | 'r'
/** Which of the two bodies */
export type Sex = 'male' | 'female'

interface RawPart {
  n: string
  s: string
  m: number
  g: number
  c: number[]
  h: number[]
  d?: Side
  x?: number
  r?: unknown
  v?: [number, number, number]
  k?: number
  /** on the first piece of an organ that was cut: `k` and `v` of all of it together */
  a?: [number, [number, number, number]]
  o?: [number, number][]
  b?: string
  p?: string
  q?: unknown
  /** what runs along it, for vessels and nerves: a flow group of the model builder */
  f?: number
  /** which piece of the organ this is: the liver and a few others can be taken apart as surgeons do */
  z?: string
  /** 1 for what only the woman has, stored as it lies in her; 2 for what only the man has */
  w?: 1 | 2
  /** a vessel or nerve that runs in the fat under the skin */
  t?: 1
}

export interface Level {
  file: string
  bytes: number
  /** vertices that come with this level, and those of coarser levels that it uses */
  verts: number
  old: number
  indices: number
  sizes: number[]
}

/**
 * Moves places of the man's body to where they lie in the woman's. Four numbers for each: where it is, and how
 * much it goes with the skin rather than with what lies inside. Three come back.
 */
export type Carry = (places: Float32Array) => Float32Array

export interface Manifest {
  count: number
  /** the fields that turn the man's body into the woman's: the engine and the tool each read them */
  shape: { file: string; bytes: number }
  /** the box that places are measured in */
  lo: number[]
  hi: number[]
  systems: { key: string; levels: Level[] }[]
  parts: RawPart[]
  groups: string[][]
  dofs: { name: string; min: number; max: number }[]
  /** `list`: part and number of points of each line, one after another */
  lines: { file: string; points: number; sizes: number[]; list: [number, number][]; rMax: number; tauMax: number }
}

export interface MuscleText {
  n: string
  p: number[]
  also?: string[]
  o?: string
  i?: string
  v?: string
  r?: [string, ...number[]]
  a?: [string, number][]
  d?: string
}

/** A place on a bone that has a name of its own: on the left side, in metres */
export interface Place {
  n: string
  on: string
  p: [number, number, number]
  r: number
  also?: string[]
}

export interface Content {
  muscles: MuscleText[]
  routes: Record<string, { p: number[]; own: number; last: number; tract: number }>
  also: Record<string, string[]>
  /** groups that surgeons and pathologists name, such as the levels of the axillary nodes. `w`: 1 for one that is
   *  only a group in the woman */
  sets: { n: string; p: string[]; also?: string[]; w?: number }[]
  places: Place[]
}

/** Something a person can point at or look up. Often one structure on each side; for muscles, all of their heads. */
export interface Entity {
  index: number
  slug: string
  title: string
  /** name in the atlas, which also keys the Latin and the description */
  name: string
  kind: Kind
  /** parts on the left, or on the midline */
  left: number[]
  /** parts on the right; empty for midline structures */
  right: number[]
  muscle?: MuscleText
  also: string[]
  /** set when this stands for a whole group, such as the cervical vertebrae */
  group?: boolean
  /** a group that surgeons name, across the divisions of the atlas */
  set?: boolean
  /** set when this is a piece of an organ, which it is part of */
  piece?: boolean
  /** missing in some people */
  variable?: boolean
  size: number
}

export type Kind = 'Muscle' | 'Tendon and fascia' | 'Fat' | 'Bone' | 'Joint' | 'Artery' | 'Vein' | 'Nerve' | 'Brain and senses' | 'Heart' | 'Organ' | 'Lymph' | 'Skin'

const KINDS: Record<string, Kind> = {
  muscle: 'Muscle', fascia: 'Tendon and fascia', fat: 'Fat', deep: 'Tendon and fascia', bone: 'Bone', joint: 'Joint', artery: 'Artery', vein: 'Vein', nerve: 'Nerve', brain: 'Brain and senses', heart: 'Heart', organ: 'Organ', lymph: 'Lymph', skin: 'Skin',
}
/** Material of cartilage, and of a sheet of fibres */
const GRISTLE = 16, FILM = 20
const kindOfPart = (p: RawPart): Kind => (p.s === 'fat' && p.m === FILM ? 'Tendon and fascia' : p.s === 'deep' && p.m === GRISTLE ? 'Bone' : KINDS[p.s])

/** What a structure is, in a word: some that stand among the bones or tendons are neither */
export const wordFor = (e: Entity): string => (/bursa/i.test(e.title) ? 'Bursa' : /^Auricular cartilage/.test(e.title) ? 'Cartilage' : e.kind)

/** Flow group of the lymph vessels */
const LYMPH = 7

const FINGERS = ['thumb', 'index finger', 'middle finger', 'ring finger', 'little finger']
const TOES = ['big toe', 'second toe', 'third toe', 'fourth toe', 'little toe']
const ORDER = ['first', 'second', 'third', 'fourth', 'fifth']
const HEADS = new Map(Object.entries(UNITS).filter(([, p]) => p.length === 1).map(([unit, [part]]) => [part, unit]))

// Labels in the brain model that are shorthand rather than names
const RENAMED: Record<string, string> = {
  'Lat_Fis-ant-Vertical': 'Lateral sulcus, ascending branch', 'Lat_Fis-ant-Horizont': 'Lateral sulcus, anterior branch', 'Lat_Fis-post': 'Lateral sulcus, posterior branch',
  'Sulcus interm_prim-Jensen': 'Intermediate sulcus of Jensen', 'Insula (Subcentral gyrus and ant. and post. sulci*)': 'Subcentral gyrus and sulci', Hypophysis: 'Pituitary gland',
  // Each body has its own, so there is no need to say whose it is
  'Female urethra': 'Urethra',
}

/** Atlas name to the words shown on screen */
export function readable(n: string): string {
  if (HEADS.has(n)) return HEADS.get(n)!
  if (RENAMED[n]) return RENAMED[n]
  let s = n.replace(/\*/g, '').replace(/\s+/g, ' ').trim().replace(/\.$/, '')
  const whole = s[0] === '(' && /^\(([^()]*(?:\([^()]*\)[^()]*)*)\)$/.exec(s)
  if (whole) s = whole[1]
  s = s.replace(/\b(first|second|third|fourth|fifth) finger of (hand|foot)/, (_, k: string, w: string) => (w === 'hand' ? FINGERS : TOES)[ORDER.indexOf(k)])
  s = s.replace(/ \((Posteroventral part|Middle anterior part|Middle posterior part|Posterior dorsal part|Lateral part)\)/, (_, p: string) => `, ${p.toLowerCase()}`)
  return s[0].toUpperCase() + s.slice(1)
}

export const slugOf = (s: string) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')

/** Whether a place lies in a box, or just outside it */
export const inside = (b: number[], p: number[], slack = 0.002) => [0, 1, 2].every((c) => Math.abs(p[c] - b[c]) < b[c + 3] + slack)

/** One of the two bodies */
export class Atlas {
  readonly sex: Sex
  readonly entities: Entity[] = []
  /** entity of every part, or -1 */
  readonly owner: Int32Array
  /** side of every part: 0 midline, 1 left, 2 right */
  readonly sideOf: Uint8Array
  /** stored part behind every part */
  readonly source: Int32Array
  readonly twin: Int32Array
  /** system of every part, or nothing if this body does not have it */
  readonly system: string[]
  /** how many muscles deep a part lies: 0 on the surface */
  readonly layer: Uint8Array
  readonly layers: number
  readonly bySlug = new Map<string, Entity>()
  private byName = new Map<string, Entity>()
  readonly movers = new Map<string, number[]>()
  /** muscles attached to a bone, by atlas name */
  readonly attached = new Map<string, Entity[]>()
  readonly man: Manifest
  readonly content: Content
  /** for the woman, whose body is stored as the man's */
  readonly carry?: Carry

  constructor(man: Manifest, content: Content, sex: Sex = 'male', carry?: Carry) {
    this.man = man
    this.content = content
    this.sex = sex
    this.carry = carry
    const { count } = man, other = sex === 'male' ? 1 : 2
    // The other body's own parts keep their numbers, and are nothing here
    const parts = man.parts.map((p) => (p.w === other ? undefined : p))
    this.owner = new Int32Array(count).fill(-1)
    this.sideOf = new Uint8Array(count)
    this.source = new Int32Array(count)
    this.twin = new Int32Array(count).fill(-1)
    this.system = new Array<string>(count).fill('')
    man.parts.forEach((p, i) => {
      this.source[i] = i
      this.system[i] = parts[i]?.s ?? ''
      this.sideOf[i] = p.d === 'l' ? 1 : p.d === 'r' ? 2 : 0
      if (p.x !== undefined) {
        this.source[p.x] = i
        this.system[p.x] = this.system[i]
        this.twin[i] = p.x
        this.twin[p.x] = i
        this.sideOf[i] = 1
        this.sideOf[p.x] = 2
      }
    })
    // Structures that differ between left and right are stored twice
    const stored = new Map<string, number[]>(), pieces = new Map<string, number[]>(), pairs = new Map<string, number[]>()
    const put = (m: Map<string, number[]>, k: string, i: number) => (m.get(k) ?? m.set(k, []).get(k)!).push(i)
    parts.forEach((p, i) => {
      if (!p || p.s === 'patch') return
      for (const k of p.x === undefined ? [i] : [i, p.x]) {
        put(stored, `${p.s}|${p.n}`, k)
        put(pairs, `${p.s}|${p.n}|${p.z}`, k)
        if (p.z) put(pieces, p.z, k)
      }
    })
    for (const ids of pairs.values()) {
      const l = ids.filter((i) => this.sideOf[i] === 1), r = ids.filter((i) => this.sideOf[i] === 2)
      if (l.length === 1 && r.length === 1) {
        this.twin[l[0]] = r[0]
        this.twin[r[0]] = l[0]
      }
    }

    // Everyday names, and places on a structure that are known by name
    const also = (n: string) => [...(content.also[n] ?? []), ...content.places.filter((p) => p.on === n).flatMap((p) => [p.n, ...(p.also ?? [])])]
    const taken = new Set<number>()
    for (const m of content.muscles) {
      const names = new Set(m.p.map((i) => man.parts[i].n))
      const ids = [...names].flatMap((n) => stored.get(`muscle|${n}`) ?? stored.get(`deep|${n}`) ?? [])
      ids.forEach((i) => taken.add(i))
      this.add(m.n, m.n, 'Muscle', ids, { muscle: m, also: [...(m.also ?? []), ...[...names].flatMap((n) => [readable(n), ...also(n)]).filter((n) => n !== m.n)] })
    }
    // Some tendons of the muscle layer are also part of the sheet that covers it: one thing in two shapes
    for (const [k, ids] of [...stored]) {
      const tendon = k.startsWith('fascia|') && stored.get(k.replace('fascia', 'muscle'))
      if (!tendon || tendon.some((i) => taken.has(i))) continue
      tendon.push(...ids)
      stored.delete(k)
    }
    for (const [k, ids] of stored) {
      const n = k.slice(k.indexOf('|') + 1)
      const s = k.slice(0, k.indexOf('|'))
      if (ids.some((i) => taken.has(i)) || n === 'Motor branch') continue
      const tendon = s === 'muscle'
      this.add(readable(n), n, tendon ? 'Tendon and fascia' : kindOfPart(this.raw(ids[0])), ids, { also: also(n), variable: n.startsWith('(') })
    }
    for (const [n, ids] of pieces) this.add(n, n, kindOfPart(this.raw(ids[0])), ids, { also: also(n), piece: true })
    const sets = content.sets.filter((s) => s.w !== other)
    // Groups with a few members, such as the lumbar vertebrae or the brachial plexus
    const members = new Map<string, Set<number>>()
    parts.forEach((p, i) => {
      if (!p || p.s === 'patch' || p.s === 'skin' || p.n === 'Motor branch') return
      for (const g of man.groups[p.g] ?? []) {
        if (!members.has(g)) members.set(g, new Set())
        members.get(g)!.add(i)
        if (p.x !== undefined) members.get(g)!.add(p.x)
      }
    })
    for (const [g, ids] of members) {
      const owners = new Set([...ids].map((i) => this.owner[i]))
      if (owners.size < 2 || owners.size > 140 || this.byName.has(g) || sets.some((s) => s.n === g) || /^Regions? |system|^Muscles? of (upper|lower) limb/i.test(g)) continue
      const kinds = new Map<Kind, number>()
      for (const o of owners) kinds.set(this.entities[o].kind, (kinds.get(this.entities[o].kind) ?? 0) + 1)
      const kind = [...kinds].sort((a, b) => b[1] - a[1])[0][0]
      this.add(readable(g), g, kind, [...ids], { also: also(g), group: true })
    }
    for (const { n, p, also = [] } of sets) {
      const of = p.map((x) => this.byName.get(x)).filter((e) => e !== undefined)
      if (of.length) this.add(n, n, of[0].kind, of.flatMap((e) => [...e.left, ...e.right]), { also, group: true, set: true })
    }

    this.layer = new Uint8Array(count)
    this.layers = this.peel()
    for (const e of this.entities) if (e.muscle?.r) {
      const k = e.muscle.r[0]
      if (!this.movers.has(k)) this.movers.set(k, [])
      this.movers.get(k)!.push(e.index)
    }
    const muscles = new Map<string, number>(), known = new Map<string, Entity | undefined>()
    parts.forEach((p, i) => p?.s === 'muscle' && !muscles.has(p.n) && muscles.set(p.n, i))
    for (const p of parts) {
      if (p?.s !== 'patch' || !p.b) continue
      const bone = p.b.replace(/\.[lr]$/, '')
      if (!known.has(p.n)) known.set(p.n, this.muscleNamed(p.n, muscles))
      const m = known.get(p.n)
      if (!m) continue
      if (!this.attached.has(bone)) this.attached.set(bone, [])
      const list = this.attached.get(bone)!
      if (!list.includes(m)) list.push(m)
    }
  }

  private add(title: string, name: string, kind: Kind, ids: number[], more: Partial<Entity>) {
    let slug = slugOf(title)
    if (this.bySlug.has(slug)) slug += '-' + slugOf(kind)
    let size = 0
    for (const i of ids) {
      const [x, y, z] = this.raw(i).h
      size = Math.max(size, Math.sqrt(x * x + y * y + z * z))
    }
    const e: Entity = {
      index: this.entities.length, slug, title, name, kind, also: [], size,
      left: ids.filter((i) => this.sideOf[i] !== 2), right: ids.filter((i) => this.sideOf[i] === 2), ...more,
    }
    this.entities.push(e)
    this.bySlug.set(slug, e)
    if (!this.byName.has(name)) this.byName.set(name, e)
    if (!e.group && !e.piece) for (const i of ids) this.owner[i] = e.index
  }

  raw(i: number): RawPart {
    return this.man.parts[this.source[i]]
  }

  /** By atlas name, muscle name or group name */
  named(n: string): Entity | undefined {
    return this.byName.get(n) ?? this.bySlug.get(slugOf(n))
  }

  /** The muscle an attachment on a bone belongs to: `muscles` lists the first part of each name */
  private muscleNamed(n: string, muscles: Map<string, number>): Entity | undefined {
    for (const [name, i] of muscles) if (n.includes(name)) return this.entities[this.owner[i]]
    return this.named(n)
  }

  of(part: number): Entity | undefined {
    return this.entities[this.owner[part]]
  }

  /** What a group or an organ is made up of, in its largest pieces */
  members(e: Entity): Entity[] {
    const all = (x: Entity) => [...x.left, ...x.right]
    const own = new Set(all(e))
    const inside = this.entities.filter((x) => x !== e && (e.set || !x.set) && x.left.length + x.right.length < own.size && all(x).every((i) => own.has(i)))
    const sets = inside.map((x) => new Set(all(x)))
    return inside.filter((x, k) => !sets.some((s, j) => j !== k && s.size > sets[k].size && all(x).every((i) => s.has(i)))).sort((a, b) => a.title.localeCompare(b.title, 'en', { numeric: true }))
  }

  /** What a vessel carries; nothing for everything that is no vessel */
  carries(e: Entity): 'blood' | 'lymph' | undefined {
    const f = Math.max(-1, ...e.left.concat(e.right).map((i) => this.raw(i).f ?? -1))
    return e.kind === 'Artery' || e.kind === 'Vein' ? 'blood' : e.kind === 'Lymph' && f === LYMPH ? 'lymph' : undefined
  }

  /** The box around a part with the body at rest, as it is stored: its middle, then half its size */
  box(i: number): [number, number, number, number, number, number] {
    const { c, h } = this.raw(i)
    return [this.source[i] === i ? c[0] : -c[0], c[1], c[2], h[0], h[1], h[2]]
  }

  private rooms = new Map<number, number[]>()
  /** The same where the part lies in this body */
  room(i: number): number[] {
    const b = this.box(i)
    // Her own skin, and the fat below it, are stored like those around them
    if (!this.carry || (this.raw(i).w && this.raw(i).s !== 'skin' && this.raw(i).s !== 'fat')) return b
    let out = this.rooms.get(i)
    if (!out) {
      const skin = this.system[i] === 'skin' ? 1 : 0
      const p = this.carry(Float32Array.from([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]].flatMap((d) => [0, 1, 2].map((k) => b[k] + d[k] * b[k + 3]).concat(skin))))
      const mid = [p[0], p[1], p[2]]
      out = [...mid, ...mid.map((x, k) => Math.abs(p[3 + k * 4] - x))]
      this.rooms.set(i, out)
    }
    return out
  }

  /** Lymph nodes that a way leads through */
  nodesOn(way: [number, number, number][]): number[] {
    const out: number[] = []
    this.system.forEach((k, i) => {
      if (k !== 'lymph' || this.raw(i).f !== undefined) return
      const b = this.room(i)
      if (way.some((p) => inside(b, p))) out.push(i)
    })
    return out
  }

  paired(e: Entity): boolean {
    return e.right.length > 0 && e.left.some((i) => this.sideOf[i] === 1)
  }

  /** Parts of an entity on one side, or both. `sheet`: as part of the fascia under the skin, where it is that too */
  ids(e: Entity, side: Side | 'both', sheet = false): number[] {
    const ids = !this.paired(e) || side === 'both' ? [...e.left, ...e.right] : side === 'l' ? e.left : [...e.left.filter((i) => this.sideOf[i] === 0), ...e.right]
    const some = ids.filter((i) => (this.system[i] === 'fascia') === sheet)
    return some.length ? some : ids
  }

  /** The same parts without the fat around them, unless that is all there is. For the breast: its gland. */
  flesh(parts: number[]): number[] {
    const own = parts.filter((i) => this.system[i] !== 'fat')
    return own.length ? own : parts
  }

  /** Muscles lying over an entity, largest share first */
  over(e: Entity): Entity[] {
    const share = new Map<number, number>()
    for (const i of e.left) for (const [o, f] of this.raw(i).o ?? []) {
      const w = this.owner[o]
      if (w >= 0 && w !== e.index && f > 0.12 && this.system[o] !== 'skin') share.set(w, Math.max(share.get(w) ?? 0, f))
    }
    return [...share].sort((a, b) => b[1] - a[1]).map(([w]) => this.entities[w])
  }

  /** Cover and view of an organ that was cut in pieces, when all of it is meant */
  private whole(e: Entity) {
    const [first] = e.left
    return e.left.length > 1 && e.left.every((i) => this.raw(i).n === this.raw(first).n) ? this.raw(e.left.find((i) => this.raw(i).a) ?? first).a : undefined
  }

  /** 0 in full view, 1 completely hidden by what lies over it */
  cover(e: Entity): number {
    const whole = this.whole(e)
    if (whole) return whole[0]
    let a = 0, b = 0
    for (const i of e.left) {
      const w = Math.hypot(...this.raw(i).h) ** 2
      a += (this.raw(i).k ?? 0) * w
      b += w
    }
    return b ? a / b : 0
  }

  /** Direction from which an entity is seen best: yaw and pitch in radians */
  view(e: Entity, side: Side | 'both'): [number, number] {
    const whole = this.whole(e)
    let [x, y, z] = whole ? whole[1] : [0, 0, 0]
    if (!whole) for (const i of e.left) {
      const v = this.raw(i).v
      if (!v) continue
      const w = Math.hypot(...this.raw(i).h)
      x += v[0] * w
      y += v[1] * w
      z += v[2] * w
    }
    if (side === 'r') x = -x
    if (side === 'both') x *= 0.35
    const l = Math.hypot(x, y, z)
    if (l < 1e-6) return [0.4, 0.05]
    return [Math.atan2(x, z), Math.max(-0.5, Math.min(0.6, Math.asin(y / l)))]
  }

  /** Depth of each muscle: one more than the deepest muscle that covers a good part of it. */
  private peel(): number {
    const parts = this.man.parts
    const memo = new Map<number, number>()
    const depth = (i: number, seen: Set<number>): number => {
      if (memo.has(i)) return memo.get(i)!
      if (seen.has(i)) return 0
      seen.add(i)
      let d = 0
      for (const [o, f] of parts[i].o ?? []) {
        const s = this.source[o]
        if (parts[s].s === 'muscle' && f > 0.3 && s !== i) d = Math.max(d, 1 + depth(s, seen))
      }
      seen.delete(i)
      memo.set(i, d)
      return d
    }
    let top = 0
    parts.forEach((p, i) => {
      if (p.s !== 'muscle' && p.s !== 'deep') return
      const d = Math.min(5, depth(i, new Set()))
      this.layer[i] = d
      if (p.x !== undefined) this.layer[p.x] = d
      top = Math.max(top, d)
    })
    return top + 1
  }
}
