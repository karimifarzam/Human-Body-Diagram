// Finds the structure that a report means. Only names that are known count, in any of their usual forms: a
// near miss is never taken for the thing itself, since that would show the wrong part of the body.
import { readable, type Atlas, type Entity } from '../body/atlas.ts'
import { NIPPLE, type Sided } from './format.ts'

type Vec = [number, number, number]

/** Where on a structure: a ball around a named place (or around two, one on each side), either end of a muscle, or towards some directions,
 *  from -1 to 1 along each axis of the box around it (left, up, front), and perhaps so many metres that way */
export type Spot = { ball: Vec; r: number; both?: boolean } | { end: 'origin' | 'insertion' } | { toward: Vec; far?: number }

export interface Match {
  entity: Entity
  /** what to call it on screen */
  title: string
  side?: Sided
  spot?: Spot
  /** only these parts of the entity, such as one head of a muscle */
  only?: number[]
}

const ROMAN = ['', 'i', 'ii', 'iii', 'iv', 'v', 'vi', 'vii', 'viii', 'ix', 'x', 'xi', 'xii']
const ORDINAL = ['', 'first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth', 'ninth', 'tenth', 'eleventh', 'twelfth']
const ODD: Record<string, string> = { menisci: 'meniscus', bronchi: 'bronchus', testes: 'testis', disk: 'disc', disks: 'disc', ureteric: 'ureter', esophageal: 'esophagus', glands: 'gland', mid: 'middle', lt: 'left', rt: 'right', superficialis: 'superficialis', smas: 'smas' }

/** Words as they are compared: no accents, capitals, plurals or little words, one spelling, plain numbers */
export function words(s: string): string[] {
  // `SMAs` are several of the SMA, an artery of the gut. `SMAS` is a layer of the face.
  return s.replace(/\b([A-Z]{2,})s\b/g, '$1').toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/['’]s\b/g, '').replace(/[^a-z0-9]+/g, ' ').trim().split(' ').flatMap((w) => {
    if (!w || w === 'the' || w === 'a' || w === 'an') return []
    const nth = /^(\d{1,2})(st|nd|rd|th)$/.exec(w)
    if (nth) return [ORDINAL[Number(nth[1])] ?? w]
    // Station 4R
    const lr = /^(\d{1,2})([lr])$/.exec(w)
    if (lr) return [lr[1], lr[2] === 'l' ? 'left' : 'right']
    const [, r, ab] = /^([ivx]+)([ab]?)$/.exec(w) ?? []
    if (r && ROMAN.includes(r)) return [`${ROMAN.indexOf(r)}${ab}`]
    if (ODD[w]) return [ODD[w]]
    let x = w.replace(/ae$/, 'a').replace(/ae|oe/g, 'e')
    if (x.length > 3 && /ies$/.test(x)) x = x.slice(0, -3) + 'y'
    else if (x.length > 3 && /[^sui]s$/.test(x)) x = x.slice(0, -1)
    return [ODD[x] ?? x]
  })
}

/** Little words, and kinds that people leave out or add as they like */
const LOOSE = new Set(['of', 'and', 'in', 'on', 'to', 'muscle', 'gland', 'lymph', 'lymphatic'])
const keyOf = (w: string[]) => w.join(' ')
const bagOf = (w: string[]) => [...new Set(w.filter((x) => !LOOSE.has(x)))].sort().join(' ')

const AXES: [RegExp, Vec][] = [
  [/^(upper|superior|top|high|cranial|cephalad)$/, [0, 1, 0]], [/^(lower|inferior|bottom|low|caudal)$/, [0, -1, 0]],
  [/^(front|anterior|ventral)$/, [0, 0, 1]], [/^(back|posterior|dorsal|rear)$/, [0, 0, -1]],
  // On the stored left side. A structure on the midline has a left and a right of its own.
  [/^(inner|medial|inside)$/, [-1, 0, 0]], [/^(outer|lateral|outside)$/, [1, 0, 0]],
  [/^left$/, [1, 0, 0]], [/^right$/, [-1, 0, 0]],
]
const FILL = /^(third|half|part|end|pole|portion|aspect|side|surface|quadrant|region|zone|of|at|in|near|edge|border|wall|area|horn|corner|rim|margin|sector|and|1|2|3)$/

/** Directions in words, or nothing if any word is no direction */
export function directions(text: string, box?: number[]): Vec | null {
  const out: Vec = [0, 0, 0]
  const all = words(text.replace(/(antero|postero|supero|infero|medio|latero)/gi, (_, w: string) => ({ antero: 'anterior ', postero: 'posterior ', supero: 'superior ', infero: 'inferior ', medio: 'medial ', latero: 'lateral ' })[w.toLowerCase()]!))
  let some = false
  for (const w of all) {
    if (/^(middle|central|center|centre|midshaft|shaft)$/.test(w)) {
      some = true
      continue
    }
    if (/^(proximal|distal)$/.test(w)) {
      // Away from the trunk: down the limbs, and forward along the foot
      const long = box && box[2] > box[1] ? 2 : 1, way = w === 'distal' ? 1 : -1
      out[long] = long === 2 ? way : -way
      some = true
      continue
    }
    const axis = AXES.find(([re]) => re.test(w))
    if (axis) {
      axis[1].forEach((v, i) => v && (out[i] = v))
      some = true
    } else if (!FILL.test(w)) return null
  }
  return some ? out : null
}

/** `10 o'clock`, as reports on the breast say it */
export const CLOCK = /\b(1[0-2]|0?[1-9])(?:[:.]([0-5]\d))?\s*o\s*['’]?\s*clock\b/i

/** Where that is on a breast: the hours are those of a clock on the chest as seen from in front, so that 3 is outer on
 *  the left and inner on the right. As stored, for the left side. */
export function hour(at: string, side: Sided | undefined): Spot | null {
  const c = CLOCK.exec(at), from = NIPPLE.exec(at)
  if (!c || (side !== 'left' && side !== 'right')) return null
  const turn = ((Number(c[1]) % 12) + Number(c[2] ?? 0) / 60) * (Math.PI / 6)
  return { toward: [Math.sin(turn) * (side === 'left' ? 1 : -1), Math.cos(turn), 0], ...(from && { far: Number(from[1].replace(',', '.')) * (from[2].toLowerCase() === 'cm' ? 0.01 : 0.001) }) }
}

interface Entry { entity: Entity; title: string; spot?: Spot; only?: number[]; rank: number }

export class Names {
  /** by name; nothing where a name stands for two things */
  private exact = new Map<string, Entry | null>()
  private bags = new Map<string, Entry | null>()
  private atlas: Atlas

  constructor(atlas: Atlas) {
    this.atlas = atlas
    const { places } = atlas.content
    for (const p of places) {
      const entity = this.host(p.on)
      if (entity) for (const n of [p.n, ...(p.also ?? [])]) this.put(n, { entity, title: p.n, spot: { ball: p.p, r: p.r }, rank: 0 })
    }
    for (const e of atlas.entities) {
      this.put(e.title, { entity: e, title: e.title, rank: 1 })
      this.put(e.name, { entity: e, title: e.title, rank: 1 })
    }
    // A muscle of several heads, or with a tendon that has a name of its own: each can be meant alone
    for (const e of atlas.entities) {
      if (!e.muscle) continue
      const heads = new Map<string, number[]>()
      for (const i of [...e.left, ...e.right]) heads.set(atlas.raw(i).n, [...(heads.get(atlas.raw(i).n) ?? []), i])
      if (heads.size > 1) for (const [n, only] of heads) for (const x of [n, readable(n), ...(atlas.content.also[n] ?? [])]) this.put(x, { entity: e, title: readable(n), only, rank: 2 })
    }
    for (const e of atlas.entities) for (const n of e.also) this.put(n, { entity: e, title: e.title, rank: 2.5 })
    for (const e of atlas.entities) {
      if (/ (bone|cartilage)$/.test(e.title) && !/^Hip/.test(e.title)) this.put(e.title.replace(/ \S+$/, ''), { entity: e, title: e.title, rank: 3 })
      // `Hip` is the joint
      if (e.kind === 'Joint') for (const n of [e.title, ...e.also]) if (/^\S+ joint$/.test(n)) this.put(n.slice(0, -6), { entity: e, title: e.title, rank: 3 })
      // `Quadriceps femoris (rectus femoris)` and the like are also known by what stands in front
      const plain = e.title.replace(/ \([^)]*\)$/, '')
      if (plain !== e.title) this.put(plain, { entity: e, title: e.title, rank: 3 })
    }
  }

  /** Latin names count once they have arrived */
  latin(of: (e: Entity) => string | undefined) {
    for (const e of this.atlas.entities) {
      const la = of(e)
      if (la) this.put(la, { entity: e, title: e.title, rank: 4 })
    }
  }

  private host(on: string): Entity | undefined {
    const i = this.atlas.man.parts.findIndex((p, k) => p.n === on && p.s !== 'patch' && this.atlas.of(k))
    return i < 0 ? undefined : this.atlas.of(i)
  }

  private put(name: string, e: Entry) {
    // Ilio-inguinal, ilioinguinal
    if (/[a-z]-[a-z]/.test(name)) this.put(name.replace(/([a-z])-(?=[a-z])/g, '$1'), e)
    const w = words(name), k = keyOf(w), b = bagOf(w)
    const was = this.exact.get(k), level = this.rank.get(k) ?? 9
    if (e.rank < level) {
      this.exact.set(k, e)
      this.rank.set(k, e.rank)
    } else if (e.rank === level && was && !this.same(was, e)) this.exact.set(k, null)
    // The words in another order will do if they can only mean one thing
    const same = this.bags.get(b)
    if (same === undefined) this.bags.set(b, e)
    else if (same && !this.same(same, e)) this.bags.set(b, same.rank < e.rank ? same : same.rank > e.rank ? e : null)
  }
  private rank = new Map<string, number>()
  private same = (a: Entry, b: Entry) => a.entity === b.entity && !a.spot === !b.spot && !a.only === !b.only

  private look(w: string[], loose = false): Entry | undefined {
    return this.exact.get(keyOf(w)) ?? (loose ? this.bags.get(bagOf(w)) ?? undefined : undefined)
  }

  /** What a name means, or nothing. More than one for `levels I to III`. */
  find(name: string): Match[] {
    const w = words(name.replace(/\([^)]*\)$/, (x) => (/^\((left|right|both|l|r)\)$/i.test(x) ? ` ${x.slice(1, -1)}` : x)))
    if (!w.length) return []
    const several = this.several(w)
    if (several) return several
    const one = this.one(w)
    if (one) return [one]
    // With a side in front, behind or in between
    const sides = w.filter((x) => x === 'left' || x === 'right' || x === 'bilateral' || x === 'both')
    if (sides.length === 1) {
      const rest = this.one(w.filter((x) => x !== sides[0] && x !== 'side'))
      if (rest) return [{ ...rest, side: sides[0] === 'left' || sides[0] === 'right' ? sides[0] : 'both' }]
    } else if (!sides.length) {
      // Renal arteries and a few others go by a name of their own on each side
      const both = (['left', 'right'] as const).flatMap((side) => {
        const e = this.look([side, ...w])
        return e && !e.spot ? [{ entity: e.entity, title: e.title, side }] : []
      })
      if (both.length === 2) return both
    }
    // `Thoracodorsal bundle`, `uterine vessels`
    const last = w[w.length - 1], base = w.filter((x) => x !== last && x !== 'neurovascular')
    if (base.length && (last === 'bundle' || last === 'vessel')) {
      const all = [...(last === 'bundle' ? ['nerve'] : []), 'artery', 'vein'].map((k) => this.find([...base, k].join(' '))).filter((f) => f.length === 1)
      if (all.length > 1) return all.flat()
    }
    // Level IIb is part of what the body knows as level II
    if (w.includes('level') && w.some((x) => /^\d[ab]$/.test(x))) return this.find(w.map((x) => x.replace(/^(\d)[ab]$/, '$1')).join(' '))
    return []
  }

  /** `Levels I to III`, `segments 5 and 6` */
  private several(w: string[]): Match[] | null {
    const at = w.findIndex((x) => x === 'level' || x === 'segment')
    if (at < 0) return null
    let end = at + 1
    const from: string[] = []
    while (end < w.length && /^(\d{1,2}[ab]?|and|to)$/.test(w[end])) from.push(w[end++])
    const numbers = from.filter((x) => /^\d/.test(x))
    if (numbers.length < 2) return null
    const all = numbers.length === 2 && !from.includes('and') && /^\d+$/.test(numbers.join('')) && Number(numbers[1]) > Number(numbers[0])
      ? Array.from({ length: Number(numbers[1]) - Number(numbers[0]) + 1 }, (_, i) => String(Number(numbers[0]) + i))
      : numbers
    const found = all.map((n) => this.find([...w.slice(0, at + 1), n, ...w.slice(end)].join(' ')))
    return found.every((f) => f.length === 1) ? found.flat() : null
  }

  /** Whether a name is known, but for more than one thing */
  shared(name: string): boolean {
    const w = words(name).filter((x) => x !== 'left' && x !== 'right' && x !== 'both')
    return this.exact.get(keyOf(w)) === null || (!this.exact.has(keyOf(w)) && this.bags.get(bagOf(w)) === null)
  }

  private one(w: string[]): Match | null {
    const to = ({ entity, title, spot, only }: Entry, more?: Partial<Match>): Match => ({ entity, title, ...(spot && { spot }), ...(only && { only }), ...more })
    const hit = this.look(w)
    if (hit) return to(hit)
    const s = keyOf(w)

    // The spine: `L3`, `lumbar vertebra L3`, `L4/5`, `disc L5-S1`
    const disc = /^(?:intervertebral |disc |space |level |between )*([ctl])(\d{1,2}) (?:and )?([ctls])?(\d{1,2})(?: intervertebral| disc| level| space| segment| joint| motion)*$/.exec(s)
    if (disc) {
      const [, a, m, b = a, n] = disc
      const e = this.atlas.named(`Intervertebral disc ${a.toUpperCase()}${m}-${b.toUpperCase()}${n}`)
      return e ? { entity: e, title: e.title } : null
    }
    const vertebra = /^(?:lumbar |thoracic |cervical |sacral |vertebral |body |of |vertebra )*([ctls])(\d{1,2})(?: vertebral| vertebra| body)*$/.exec(s)
    if (vertebra) {
      const [, k, n] = vertebra, up = `${k.toUpperCase()}${n}`
      const e = this.atlas.named(k === 's' ? 'Sacrum' : up === 'C1' ? 'Atlas (C1)' : up === 'C2' ? 'Axis (C2)' : `Vertebra ${up}`)
      return e ? { entity: e, title: e.title, ...(k === 's' && { title: `Sacrum, ${up}`, spot: { toward: [0, 1.5 - Number(n) * 0.5, 0] as Vec } }) } : null
    }
    const cranial = /^(?:cn|cranial nerve) ?(\d{1,2})$/.exec(s)?.[1] ?? (/ cranial nerve$/.test(s) ? String(ORDINAL.indexOf(w[0])) : undefined)
    if (cranial && ROMAN[Number(cranial)]) {
      const e = this.atlas.entities.find((x) => x.title.endsWith(`nerve (${ROMAN[Number(cranial)].toUpperCase()})`))
      return e ? { entity: e, title: e.title } : null
    }
    const rib = /^rib (\d{1,2})$/.exec(s)
    if (rib) return this.one([ORDINAL[Number(rib[1])] ?? '', 'rib'])

    // Tendons belong to their muscles, and are where these end
    const tendon = /^(?:(proximal|distal) )?(?:tendon of )?(.+?)(?: muscle)?(?: tendon)?(?: (origin|insertion))?$/.exec(/^(origin|insertion) of /.test(s) ? s.replace(/^(\w+) of (.+)$/, '$2 $1') : s)
    if (tendon && (/tendon/.test(s) || tendon[3])) {
      const e = this.look(tendon[2].split(' '), true)
      if (e?.entity.muscle) {
        const end = tendon[3] === 'origin' || (tendon[1] === 'proximal' && !tendon[3]) || (/^long head of biceps/.test(tendon[2]) && tendon[1] !== 'distal') ? 'origin' : 'insertion'
        return to(e, { title: `${e.title}${/tendon/.test(s) ? ' tendon' : `, ${end}`}`, spot: { end } })
      }
    }
    const horn = /^(?:(anterior|posterior) horn (?:of )?)?(medial|lateral) meniscus(?: (anterior|posterior) horn)?$/.exec(s)
    if (horn && (horn[1] ?? horn[3])) {
      const e = this.look([horn[2], 'meniscus'])
      if (e) return to(e, { title: `${e.title}, ${horn[1] ?? horn[3]} horn`, spot: { toward: [0, 0, (horn[1] ?? horn[3]) === 'anterior' ? 1 : -1] } })
    }

    const loose = this.look(w, true)
    if (loose) return to(loose)

    // `Upper third of humerus`, `liver, back`: as many directions as there are, and what is left is the name
    for (const front of [true, false]) {
      let n = 0
      const at = (i: number) => w[front ? i : w.length - 1 - i]
      while (n < w.length - 1 && (AXES.some(([re]) => re.test(at(n))) || FILL.test(at(n)) || /^(middle|central|center|shaft|proximal|distal)$/.test(at(n)))) n++
      for (; n > 0; n--) {
        const part = front ? w.slice(n) : w.slice(0, -n), rest = front ? w.slice(0, n) : w.slice(-n)
        const e = this.look(part)
        // The left kidney is a side, not the left of a kidney
        if (!e || e.spot || (rest.some((x) => x === 'left' || x === 'right') && this.atlas.paired(e.entity))) continue
        const d = directions(rest.join(' '), this.boxOf(e.entity))
        if (d) return to(e, { title: `${e.title}, ${rest.filter((x) => x !== 'of').join(' ')}`, spot: { toward: d } })
      }
    }
    return null
  }

  private boxOf(e: Entity): number[] | undefined {
    const i = e.left[0] ?? e.right[0]
    return i === undefined ? undefined : this.atlas.raw(i).h
  }

  /** The place on a structure that `at` means: a piece of it, a named place, an end of a muscle, or a direction */
  on(m: Match, at: string, side?: Sided): Match | null {
    const w = words(at)
    if (!w.length) return m
    if (CLOCK.test(at)) {
      const spot = /breast|mammary/i.test(m.entity.title) ? hour(at, side) : null
      return spot && { ...m, title: `${m.title}, ${at.toLowerCase()}`, spot }
    }
    const here = new Set([...m.entity.left, ...m.entity.right])
    const inside = (x: Match) => x.entity === m.entity || [...x.entity.left, ...x.entity.right].every((i) => here.has(i))
    const name = words(m.entity.title)
    // `neck` on a femur, `segment VII` in a liver, `left lobe` of a thyroid gland
    for (const tried of [[...w, 'of', ...name], [...name, ...w], [...w, ...name], w]) {
      const e = this.look(tried, true)
      if (e && inside(e) && (e.spot || e.only || e.entity !== m.entity)) return { ...m, entity: e.entity, title: e.title, spot: e.spot, only: e.only }
    }
    if (m.entity.muscle && w.some((x) => /^(origin|insertion|tendon|attachment)$/.test(x))) {
      const end = w.includes('origin') || w.includes('proximal') ? 'origin' as const : 'insertion' as const
      return { ...m, title: `${m.title}${w.includes('tendon') ? ' tendon' : `, ${end}`}`, spot: { end } }
    }
    const d = directions(at, this.boxOf(m.entity))
    return d && { ...m, title: `${m.title}, ${at.toLowerCase()}`, spot: { toward: d } }
  }
}

