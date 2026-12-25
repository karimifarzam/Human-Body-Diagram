// What the tool says, in words that a person or an assistant can pass on.
import type { Atlas, Entity, Kind } from '../src/body/atlas.ts'
import { amount, drained, nodesIn, type Drained } from '../src/case/drain.ts'
import { STATES, type Case, type Fate } from '../src/case/format.ts'
import type { Match } from '../src/case/names.ts'
import { resolve, type Item, type Snag } from '../src/case/resolve.ts'
import type { Body } from './data.ts'
import { hintFor } from './hints.ts'

const FATES: Record<Fate, Record<Case['when'], string>> = {
  removed: { planned: 'Will be removed', done: 'Was removed', now: 'Missing' },
  repaired: { planned: 'Will be repaired', done: 'Was repaired', now: 'Repaired' },
  affected: { planned: 'Affected', done: 'Affected', now: 'Affected' },
  risk: { planned: 'Close by', done: 'Close by', now: 'Close by' },
  landmark: { planned: 'For orientation', done: 'For orientation', now: 'For orientation' },
}
const SIDES = { l: 'left', r: 'right', both: 'both sides' }

const cm = (n: number) => (n < 1 ? `${Math.round(n * 10)} mm` : `${Math.round(n * 10) / 10} cm`)
export const nameOf = (i: Item) => `${i.label ? `${i.label}: ` : ''}${i.title}${i.side && !/\b(left|right)\b/i.test(i.title) ? `, ${SIDES[i.side]}` : ''}${i.size ? `, ${cm(i.size)}` : ''}${i.known ? ` (${i.known})` : ''}`

export interface Told { value: Case; items: Item[]; snags: Snag[]; drained: Drained | null }

export async function tell(value: Case, body: Body): Promise<Told> {
  const { items, snags } = resolve(value, body.names, body.atlas)
  const out = items.filter((i) => i.state === 'removed' && !i.spot && !i.size).flatMap((i) => i.parts)
  return { value, items, snags, drained: nodesIn(body.atlas, out).length ? drained(body.atlas, await body.ways(), out) : null }
}

/** The closest names there are */
export function closest(name: string, body: Body, most = 6): string[] {
  const good = (q: string) => body.search.find(q, 12).flatMap((h) => (h.type === 'entity' && body.names.find(h.entity.title).length === 1 ? [h.entity.title] : []))
  const all = good(name)
  // Nothing of that name: try it a word at a time, long words first
  if (!all.length) for (const w of name.split(/[^\p{L}\d]+/u).filter((x) => x.length > 3 && !/^(left|right|lymph|node|nodes|nerve|artery|vein|bone|muscle|gland)$/i.test(x)).sort((a, b) => b.length - a.length)) all.push(...good(w))
  return [...new Set(all)].slice(0, most)
}

export function sayUnknown(name: string, body: Body): string {
  const hint = hintFor(name), near = hint ? [] : closest(name, body)
  return `"${name}": not a name in this body, or one that several structures share.${hint ? ` ${hint}` : near.length ? ` Do you mean ${near.map((n) => `"${n}"`).join(', ')}?` : ''}`
}

export const saySnag = (s: Snag, body: Body) => (s.kind === 'unknown' ? sayUnknown(s.part, body) : s.text)

export const sayAreas = (d: Drained) => d.areas.map((a) => {
  const twice = a.side && d.areas.some((b) => b.name === a.name && b.side !== a.side)
  return `${a.name}${twice ? ` (${SIDES[a.side!]})` : ''}: ${amount(a.share)}`
})

/** What the body leaves out once something is removed, and what is named twice */
export function after(items: Item[]): { gone: string[]; twice: string[] } {
  const whole = (i: Item) => !i.spot && !i.size, bare = (i: Item) => nameOf({ ...i, label: undefined, size: undefined, known: undefined })
  const gone = items.filter((i) => i.state === 'removed').map((i) => (i.size ? `${i.label ?? 'The finding'} of ${cm(i.size)}. ${bare(i)}: the rest of it stays` : i.spot ? `${bare(i)}, but not the rest of the ${lower(i.entity.title)}` : bare(i)))
  const twice = items.flatMap((i, k) => items.slice(k + 1).filter((j) => whole(i) && whole(j) && i.state !== j.state && i.parts.some((p) => j.parts.includes(p))).map((j) => {
    const [first, last] = STATES.indexOf(i.state) < STATES.indexOf(j.state) ? [i, j] : [j, i]
    return `${bare(first)} is there as "${first.state}" and as "${last.state}". The body draws it as "${first.state}".`
  }))
  return { gone, twice }
}

/** Everything that the link shows, as a list */
export function sayCase({ value, items, drained: d }: Told): string {
  const lines = [value.title]
  for (const f of STATES) {
    const own = items.filter((i) => i.state === f)
    own.forEach((i, k) => lines.push(`  ${(k ? '' : FATES[f][value.when]).padEnd(18)}${nameOf(i)}`))
  }
  const { gone, twice } = after(items)
  if (gone.length) lines.push('', `Gone in the view "${value.when === 'planned' ? 'Afterwards' : 'Now'}":`, ...gone.map((g) => `  ${g}`))
  if (d) lines.push('', 'What drains through the nodes that are removed, on this body:', ...sayAreas(d).map((a) => `  ${a}`))
  if (twice.length) lines.push('', 'Named twice:', ...twice.map((t) => `  ${t}`))
  return lines.join('\n')
}

// ---- One structure ----

/** Its other names, without those of places on it */
function othersOf(e: Entity, atlas: Atlas): string[] {
  const places = new Set(atlas.content.places.flatMap((p) => (p.on === e.name ? [p.n, ...(p.also ?? [])] : [])))
  return e.also.filter((x) => !places.has(x))
}

const KIND: Record<Kind, string> = { Muscle: 'muscle', 'Tendon and fascia': 'tendon or fascia', Bone: 'bone', Joint: 'joint, ligament or cartilage', Artery: 'artery', Vein: 'vein', Nerve: 'nerve', 'Brain and senses': 'brain and senses', Heart: 'heart', Organ: 'organ', Lymph: 'lymph', Skin: 'region of the skin' }

const lower = (s: string) => (/^.[A-Z0-9/]/.test(s) ? s : s[0].toLowerCase() + s.slice(1))

export async function sayEntity(found: Match, body: Body): Promise<string> {
  const { atlas } = body, { entity: e, spot } = found, side = found.side === 'right' ? 'r' : 'l'
  const about = body.about(e), m = e.muscle, lines: string[] = []
  const paired = atlas.paired(e)
  if (spot) lines.push(`${found.title}: a place on this structure:`)
  lines.push(`${e.title} (${e.group ? 'group, ' : ''}${KIND[e.kind]}${paired ? ', one on each side' : ''})`)
  const say = m?.d ?? about?.t
  if (say) lines.push(say)
  if (about?.l && about.l !== e.title) lines.push(`Latin: ${about.l}`)
  const also = othersOf(e, atlas)
  if (also.length) lines.push(`Also called: ${also.map(lower).join(', ')}`)
  if (m?.o) lines.push(`Starts at: ${m.o}`)
  if (m?.i) lines.push(`Ends at: ${m.i}`)
  if (m?.v) lines.push(`Nerve: ${m.v}`)
  if (m?.a?.length) lines.push(`Blood: ${m.a.map(([n]) => n).join(', ')}`)
  const made = e.group || e.kind === 'Organ' || e.kind === 'Lymph' ? atlas.members(e) : []
  if (made.length > 1) lines.push(`Made up of: ${made.map((x) => x.title).join(', ')}`)
  const parts = atlas.ids(e, side), nodes = e.kind === 'Lymph' ? nodesIn(atlas, parts) : []
  if (nodes.length) {
    const d = drained(atlas, await body.ways(), nodes)
    if (d) lines.push(`What drains through ${nodes.length > 1 ? 'them' : 'it'}:`, ...sayAreas(d).map((a) => `  ${a}`))
  }
  const place = spot && 'ball' in spot ? { at: [spot.ball[0] * (found.side === 'right' ? -1 : 1), spot.ball[1], spot.ball[2]], r: spot.r } : null
  const near = await nearby(parts, place, body), where = `close to ${place ? 'that place' : 'it'}${paired || (place && found.side) ? ` on the ${SIDES[side]}` : ''}, on this body`
  for (const [what, sort] of [['Nerves', ['nerve']], ['Vessels', ['artery', 'vein']]] as const) {
    const own = near.filter((n) => (sort as readonly string[]).includes(n.sort)), most = 10
    if (own.length) lines.push(`${what} ${where}: ${own.slice(0, most).map(({ name, mm }) => `${name} (${mm < 1.5 ? 'touches' : `${Math.round(mm)} mm`})`).join(', ')}${own.length > most ? ` and ${own.length - most} more` : ''}`)
  }
  return lines.join('\n')
}

/** Vessels and nerves within a centimetre. Only for a place, or for what is small or thin enough for its box or its line to say where it is. */
async function nearby(parts: number[], place: { at: number[]; r: number } | null, body: Body): Promise<{ name: string; sort: string; mm: number }[]> {
  const { atlas } = body, ways = await body.ways(), own = new Set(parts)
  const lines = place ? [place] : parts.flatMap((i) => ways.course(i)), boxes = place ? [] : parts.filter((i) => !ways.course(i).length).map((i) => atlas.box(i))
  if (boxes.some((b) => Math.hypot(b[3], b[4], b[5]) > 0.045)) return []
  const out = new Map<string, { name: string; sort: string; mm: number }>()
  atlas.system.forEach((s, i) => {
    if (own.has(i) || !/^(artery|vein|nerve)$/.test(s) || atlas.raw(i).n === 'Motor branch') return
    const e = atlas.of(i)
    if (!e) return
    let least = 1
    for (const { at: [x, y, z], r } of ways.course(i)) {
      for (const b of boxes) least = Math.min(least, Math.hypot(Math.max(0, Math.abs(x - b[0]) - b[3]), Math.max(0, Math.abs(y - b[1]) - b[4]), Math.max(0, Math.abs(z - b[2]) - b[5])) - r)
      for (const l of lines) least = Math.min(least, Math.hypot(x - l.at[0], y - l.at[1], z - l.at[2]) - r - l.r)
    }
    if (least < 0.01) out.set(e.title, { name: e.title, sort: s, mm: Math.min(out.get(e.title)?.mm ?? 10, Math.max(0, least * 1000)) })
  })
  return [...out.values()].sort((a, b) => a.mm - b.mm)
}

// ---- Lists of names ----

/** File of names, what it holds, and which kinds of structure those are */
export const LISTS: [file: string, title: string, kinds: Kind[]][] = [
  ['muscles', 'Muscles, tendons and fasciae', ['Muscle', 'Tendon and fascia']], ['bones', 'Bones', ['Bone']], ['joints', 'Joints, ligaments, discs and menisci', ['Joint']],
  ['arteries', 'Arteries', ['Artery']], ['veins', 'Veins', ['Vein']], ['nerves', 'Nerves', ['Nerve']], ['brain', 'Brain, spinal cord, eye', ['Brain and senses']], ['organs', 'Organs and heart', ['Organ', 'Heart']], ['lymph', 'Lymph nodes and vessels', ['Lymph']], ['skin', 'Regions of the skin', ['Skin']],
]

export function sayList(kinds: Kind[], body: Body): string {
  const { atlas } = body, { places } = atlas.content
  return atlas.entities.filter((e) => kinds.includes(e.kind)).sort((a, b) => a.title.localeCompare(b.title, 'en', { numeric: true })).map((e) => {
    const own = places.filter((p) => p.on === e.name), also = othersOf(e, atlas)
    return `${e.title}${atlas.paired(e) ? ' [left, right]' : ''}${also.length ? `: ${also.map(lower).join('; ')}` : ''}${own.length ? `\n  Places on it: ${own.map((p) => p.n).join('; ')}` : ''}`
  }).join('\n')
}
