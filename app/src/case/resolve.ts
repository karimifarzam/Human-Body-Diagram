// Finds what a case speaks of in the atlas, and works out where on each structure it is.
import type { Atlas, Entity, Side } from '../body/atlas.ts'
import type { Case, CaseItem, Fate, Sided } from './format.ts'
import { CLOCK, words, type Match, type Names, type Spot } from './names.ts'

type Vec = [number, number, number]

export interface Item {
  /** place in the list */
  n: number
  /** the finding, if the report has a name for it */
  label?: string
  /** the structure, as the report calls it */
  title: string
  entity: Entity
  /** the name in the atlas, if the report uses another */
  known?: string
  /** only if there is one on each side */
  side?: Side | 'both'
  parts: number[]
  spot?: Spot
  /** centimetres */
  size?: number
  state: Fate
  note?: string
}

/** What stands in the way of showing an item. `part` is how the case names it. */
export interface Snag {
  part: string
  kind: 'unknown' | 'side' | 'place' | 'both'
  text: string
}

const SHORT: Record<Sided, Side | 'both'> = { left: 'l', right: 'r', both: 'both' }

const capital = (s: string) => s[0].toUpperCase() + s.slice(1)
/** The report's own words without a side in front */
const plain = (name: string) => capital(name.replace(/^(left|right|bilateral|both)\s+(?=\S)/i, '').replace(/[,\s]*\(?(left|right|bilateral|both)( side)?\)?$/i, '').trim() || name)

/** Stored as a left and a right half, and yet one thing */
const ONE = /^(Brain|Cerebrum|Telencephalon|Diencephalon|Brainstem|Midbrain|Pons|Medulla oblongata|Cerebellum|Spinal cord|Meninges|Dura|Cranial dura|Optic chiasm|Voice box|Laryngeal cartilages|Cranium|Bones of cranium|Teeth|Mouth|Aorta|Aortic bifurcation|Cerebral arterial circle|Thoracic skeleton|Pelvic diaphragm|Levator ani|External anal sphincter|Presacral nodes|Endocrine glands|Lymph nodes|Great lymphatic vessels)$/

/** Whether a report has to say which side it means: of a kidney, or of a nerve root */
export function sided(m: Match, atlas: Atlas): boolean {
  if (atlas.paired(m.entity)) return !ONE.test(m.entity.title)
  return !!m.spot && 'ball' in m.spot && Math.abs(m.spot.ball[0]) > 0.004
}

export function resolve(c: Case, names: Names, atlas: Atlas): { items: Item[]; snags: Snag[] } {
  const items: Item[] = [], snags: Snag[] = []
  c.items.forEach((q) => {
    const snag = (kind: Snag['kind'], text: string) => snags.push({ part: q.part, kind, text })
    const found = match(q, names, atlas, snag)
    found.forEach((m, k) => {
      const paired = atlas.paired(m.entity)
      const two = sided(m, atlas)
      if (two && !m.side) snag('both', `"${q.part}" exists on the left and on the right. Say which with "side", or "both".`)
      const parts = (m.only ?? atlas.ids(m.entity, 'both')).filter((p) => !paired || !m.side || m.side === 'both' || atlas.sideOf[p] !== (m.side === 'left' ? 2 : 1))
      // The right renal artery is one of a kind, but still worth calling right
      const own = words(m.entity.title), side = two || (paired && m.side) ? SHORT[m.side ?? 'both'] : paired ? undefined : own.includes('left') ? 'l' : own.includes('right') ? 'r' : undefined
      items.push({
        n: items.length, title: m.title, entity: m.entity, ...(m.known && { known: m.known }), ...(side && { side }), parts, state: q.state,
        ...(m.spot && { spot: m.spot }), ...(q.size && { size: q.size }), ...(q.label && { label: capital(q.label) }), ...(q.note && !k && { note: q.note }),
      })
    })
  })
  return { items, snags }
}

/** The parts that are taken out whole */
export const taken = (items: Item[]) => items.filter((i) => i.state === 'removed' && !i.spot && !i.size).flatMap((i) => i.parts)

/** What is not there afterwards, and with which removed item each goes: all that is removed goes by itself, and what
 *  lies within goes along, such as the lump in a thyroid lobe */
export function leaving(items: Item[], atlas: Atlas): Map<Item, Item> {
  const cuts = items.filter((i) => i.state === 'removed'), whole = cuts.filter((c) => !c.spot && !c.size), out = new Set(taken(items))
  const within = (i: Item, c: Item) => JSON.stringify(i.spot) === JSON.stringify(c.spot) && (i.size ?? Infinity) <= (c.size ?? Infinity) && i.parts.every((p) => c.parts.includes(p))
  const on = (i: Item) => (i.size ? seats(atlas, i).map((s) => s.part) : i.parts)
  const all = new Map(cuts.map((c) => [c, c]))
  for (const i of items) if (i.state !== 'removed' && i.state !== 'repaired') {
    const own = on(i), c = own.every((p) => out.has(p)) ? whole.find((x) => x.parts.includes(own[0])) : cuts.find((x) => within(i, x))
    if (c) all.set(i, c)
  }
  return all
}

/** How badly a body suits a report: by the names it does not have, then by those it only has for something else.
 *  Breast is a word for a region of the man's skin, and a structure in the woman. */
export const misfit = ({ items, snags }: { items: Item[]; snags: Snag[] }) => snags.filter((s) => s.kind === 'unknown').length * 100 + items.filter((i) => i.known).length

/** `axillary region` for the axillary nodes, or `right hypochondriac region` for the liver: that is where they are
 *  anyway, and says nothing about a part of them */
const around = (at: string, m: Match, names: Names) => {
  const own = words(m.entity.title), said = words(at).filter((w) => !/^(left|right|region|area|the|of|in|side)$/.test(w))
  return said.every((w) => own.includes(w)) || names.find(at).some((x) => x.entity.kind === 'Skin')
}

function match(q: CaseItem, names: Names, atlas: Atlas, snag: (k: Snag['kind'], text: string) => void): (Match & { known?: string })[] {
  // `Right breast at 10 o'clock`
  const [, front, hour] = (!q.at && CLOCK.test(q.part) && /^(.*?)[\s,]*(?:\bat\s+)?(\d.*)$/.exec(q.part)) || []
  if (front) q = { ...q, part: front, at: hour }
  let found = names.find(q.part)
  if (!found.length && (q.side === 'left' || q.side === 'right')) found = names.find(`${q.side} ${q.part}`)
  if (!found.length) {
    snag('unknown', `"${q.part}" is not a name that this body knows.`)
    return []
  }
  // Renal arteries and the like come as a pair of names
  if (found.length === 2 && found[0].side === 'left' && found[1].side === 'right' && (q.side === 'left' || q.side === 'right')) found = found.filter((m) => m.side === q.side)
  const one = found.length === 1
  return found.flatMap((m0) => {
    if (m0.side && q.side && m0.side !== q.side && q.side !== 'both') snag('side', `"${q.part}" says ${m0.side}, but its "side" says ${q.side}.`)
    // The side is told beside the name, unless it is part of the name
    const given = atlas.paired(m0.entity) || sided(m0, atlas) ? plain(q.part) : capital(q.part), of = m0.side ?? q.side, half = of === 'left' || of === 'right' ? of : null
    // The report's words are shown, unless they only differ in spelling. A list of levels goes by the names in the atlas.
    const same = !one || words(given).join(' ') === words(m0.title).join(' ')
    let m: Match = { ...m0, title: same ? m0.title : given, side: m0.side ?? q.side }
    // One half of something on the midline goes by a name of its own, or is where it is
    const whole = !atlas.paired(m.entity) && one && half && !words(m.entity.title).includes(half) ? half : null
    if (whole && !m.spot) {
      const own = names.find(`${whole} ${q.part}`).find((x) => x.entity !== m.entity && !x.side) ?? names.on(m, `${whole} lobe`)
      if (own && own.entity !== m.entity) m = { ...own, side: undefined }
    }
    if (q.at) {
      const at = names.on(m, q.at, m.side ?? q.side)
      if (at) m = at
      else if (CLOCK.test(q.at)) snag('place', /breast|mammary/i.test(m.entity.title) ? `"${q.at}" can be shown once it is said which breast: left or right.` : `"${q.at}" is not a place on "${m.title}": only a breast is read like a clock. Leave the place out, or put it in the note.`)
      else if (!around(q.at, m, names)) snag('place', `"${q.at}" is not a place on "${m.title}". Leave the place out if all of it is meant. Otherwise use a named place such as "femoral neck", "origin" or "insertion" of a muscle, or directions: upper, lower, middle, front, back, inner, outer.`)
    }
    if (whole && m.entity === m0.entity) {
      const x = whole === 'left' ? 1 : -1
      if (!m.spot) m = { ...m, title: `${m.title}, ${whole} side`, spot: { toward: [x, 0, 0] } }
      else if ('toward' in m.spot && !m.spot.toward[0]) m = { ...m, title: `${m.title}, ${whole}`, spot: { toward: [x, m.spot.toward[1], m.spot.toward[2]] } }
      else if ('ball' in m.spot) m = { ...m, spot: { ...m.spot, ball: [Math.abs(m.spot.ball[0]) * x, m.spot.ball[1], m.spot.ball[2]] } }
    } else if (m.side === 'both' && m.spot && 'ball' in m.spot && !atlas.paired(m.entity)) m = { ...m, spot: { ...m.spot, both: true } }
    const known = !same && m.entity === m0.entity && words(m.entity.title).join(' ') !== words(given).join(' ') ? m.entity.title : undefined
    return [{ ...m, ...(known && { known }) }]
  })
}

// ---- Where that is on the body ----

/** Part of a surface: a ball around a point, or with no radius all that lies beyond it in a direction. As the
 *  part is stored: a part on the right that is a mirror image is measured on the left. */
export interface Patch { part: number; at: Vec; r: number; dir: Vec }

const unit = (v: Vec): Vec => {
  const l = Math.hypot(...v) || 1
  return [v[0] / l, v[1] / l, v[2] / l]
}

/** Which way a direction points on a part as it is stored */
function facing(atlas: Atlas, part: number, d: Vec): Vec {
  const right = atlas.source[part] === part && atlas.sideOf[part] === 2
  return right ? [-d[0], d[1], d[2]] : d
}

export function patches(atlas: Atlas, { parts, spot }: Pick<Item, 'parts' | 'spot'>): Patch[] {
  if (!spot) return []
  return parts.flatMap((part): Patch[] => {
    const { c, h, q } = atlas.raw(part) as unknown as { c: Vec; h: Vec; q?: [number, number, number][] }
    if ('ball' in spot) return (spot.both ? [1, -1] : [1]).map((x) => ({ part, at: [spot.ball[0] * x, spot.ball[1], spot.ball[2]], r: spot.r, dir: [0, 0, 0] }))
    if ('end' in spot) {
      if (!q?.length) return []
      const [x, y, z] = spot.end === 'origin' ? q[0] : q[q.length - 1]
      return [{ part, at: [x, y, z], r: Math.min(0.035, Math.max(0.012, Math.hypot(...h) * 0.24)), dir: [0, 0, 0] }]
    }
    if (!spot.toward.some((x) => x)) return [{ part, at: c, r: Math.max(...h) * 0.36, dir: [0, 0, 0] }]
    const n = unit(facing(atlas, part, spot.toward)), t = spot.toward.filter((x) => x).length > 1 ? 0.42 : 0.33
    return [{ part, at: [0, 1, 2].map((i) => c[i] + h[i] * n[i] * t) as Vec, r: 0, dir: unit([0, 1, 2].map((i) => n[i] / Math.max(h[i], 1e-4)) as Vec) }]
  })
}

/** Where a finding sits, once for each side it is on */
export const seats = (atlas: Atlas, i: Item) => (i.side === 'both' ? [i.parts.filter((p) => atlas.sideOf[p] !== 2), i.parts.filter((p) => atlas.sideOf[p] === 2)] : [i.parts])
  .filter((parts) => parts.length).map((parts) => ({ parts, ...middle(atlas, { ...i, parts }) }))

/** The part that a finding of a known size sits on, and its middle on the body at rest, on the side where it is */
export function middle(atlas: Atlas, { parts: all, spot }: Pick<Item, 'parts' | 'spot'>): { part: number; at: Vec } {
  const parts = atlas.flesh(all)
  const flip = (part: number, [x, y, z]: Vec): Vec => [atlas.source[part] === part ? x : -x, y, z]
  const p = patches(atlas, { parts, spot })[0]
  if (p?.r) return { part: p.part, at: flip(p.part, p.at) }
  if (p && spot && 'toward' in spot) {
    const { c, h } = atlas.raw(p.part), n = unit(facing(atlas, p.part, spot.toward))
    const t = spot.far ? Math.min(0.85, spot.far / Math.hypot(...h.map((v, i) => v * n[i]))) : 0.55
    return { part: p.part, at: flip(p.part, [0, 1, 2].map((i) => c[i] + h[i] * n[i] * t) as Vec) }
  }
  // Of a group, the member nearest to the middle of them all
  const each = parts.map((i) => ({ i, c: flip(i, atlas.raw(i).c as Vec) }))
  const mid = [0, 1, 2].map((k) => each.reduce((s, a) => s + a.c[k], 0) / each.length)
  const best = each.reduce((a, b) => (Math.hypot(...b.c.map((v, k) => v - mid[k])) < Math.hypot(...a.c.map((v, k) => v - mid[k])) ? b : a))
  return { part: best.i, at: best.c }
}
