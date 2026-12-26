// What the tool says, in words that a person or an assistant can pass on.
import { wordFor, type Atlas, type Entity, type Kind, type Sex } from '../src/body/atlas.ts'
import { amount, drained, nodesIn, type Drained } from '../src/case/drain.ts'
import { FATES, STATES, type Case } from '../src/case/format.ts'
import { words, type Match } from '../src/case/names.ts'
import { leaving, misfit, resolve, taken, type Item, type Snag } from '../src/case/resolve.ts'
import { otherOf, SEXES, type Bodies, type Body } from './data.ts'
import { findingIn, hintFor } from './hints.ts'

const SIDES = { l: 'left', r: 'right', both: 'both sides' }

const cm = (n: number) => (n < 1 ? `${Math.round(n * 10)} mm` : `${Math.round(n * 10) / 10} cm`)
export const nameOf = (i: Item) => `${i.label ? `${i.label}: ` : ''}${i.title}${i.side && !/\b(left|right)\b/i.test(i.title) ? `, ${SIDES[i.side]}` : ''}${i.size ? `, ${cm(i.size)}` : ''}${i.known ? ` (${i.known})` : ''}`

/** `body`: the one it is shown on; `sure` if the case or what it names leaves no choice */
export interface Told { value: Case; body: Sex; sure: boolean; items: Item[]; leaving: Map<Item, Item>; snags: Snag[]; drained: Drained | null }

/** The body that a case is about, or else the one that has more of what it names. Nothing if they are equal in that. */
export function bodyFor(value: Case, bodies: Bodies): Sex | undefined {
  if (value.body) return value.body
  const [f, m] = SEXES.map((s) => misfit(resolve(value, bodies[s].names, bodies[s].atlas)))
  return f === m ? undefined : f < m ? 'female' : 'male'
}

export async function tell(value: Case, bodies: Bodies): Promise<Told> {
  const sex = bodyFor(value, bodies), body = bodies[sex ?? 'male'], { items, snags } = resolve(value, body.names, body.atlas)
  const out = taken(items)
  return { value, body: body.atlas.sex, sure: sex !== undefined, items, leaving: leaving(items, body.atlas), snags, drained: nodesIn(body.atlas, out).length ? drained(body.atlas, await body.ways(), out) : null }
}

export const sayBody = ({ value, body, sure }: Told) =>
  !sure ? 'Body: nothing here tells which, so it opens on the one that the person used last, at first the male one. If you know, say so: "body" is female or male.' : `Body: ${body}${value.body ? '' : ', because of what is named'}.`

// ---- Names ----

export interface Meant { sex?: Sex; body: Body; found: Match[] }

/** What a name stands for. `sex` is given where that differs between the two bodies, or only one has it. */
export function meant(name: string, bodies: Bodies, only?: Sex): Meant[] {
  const all = (only ? [only] : SEXES).map((sex) => ({ sex, body: bodies[sex], found: bodies[sex].names.find(name) }))
  const [a, b] = all.map((x) => x.found.map((m) => [m.entity.slug, m.title, m.side].join()).join(';'))
  if (a === b) return all[1].found.length ? [{ body: all[1].body, found: all[1].found }] : []
  return all.filter((x) => x.found.length)
}

const bare = (name: string) => name.trim().replace(/^(left|right|bilateral|both|lt\.?|rt\.?|l\.?|r\.?)\s+(?=\S)/i, '').replace(/[,\s]*\(?(left|right|bilateral|both)( sides?)?\)?$/i, '')

/** `GSV`, `LCx`: letters that stand for words, as reports write them */
const letters = (name: string) => /^(?=.*[A-Z].*[A-Z])[A-Za-z]{2,4}$/.exec(bare(name))?.[0]

/** All names of a structure, and of the places on it */
const namesOf = (body: Body) => [
  ...body.atlas.entities.flatMap((e) => [e.title, ...e.also].map((text) => ({ text, title: e.title }))),
  ...body.atlas.content.places.flatMap((p) => [p.n, ...(p.also ?? [])].map((text) => ({ text, title: p.n }))),
]

/** What the letters may stand for. A name in full counts before another word for the thing. */
function spelled(short: string, body: Body): string[] {
  const first = (words: string[]) => words.filter((w) => w && !/^(of|the|and|to|in|on)$/i.test(w)).map((w) => w[0]).join('').toLowerCase()
  // Radio-ulnar is one word or two, and a left common carotid artery is a common carotid artery
  const forms = (text: string) => [text, text.replace(/^(left|right) /i, '')].flatMap((t) => [/[^\p{L}\d]+/u, /[^\p{L}\d-]+/u].map((cut) => first(t.replace(/\([^)]*\)/g, ' ').split(cut))))
  const hits = namesOf(body).filter(({ text }) => !text.includes(',') && forms(text).includes(short.toLowerCase()))
  return [...hits.filter((h) => h.text === h.title), ...hits].map((h) => h.title)
}

/** `Level III nodes`: those of that number, in the neck, the armpit and the chest */
function levels(name: string, body: Body): string[] {
  const numbered = (text: string) => {
    const w = words(text)
    return w.some((x) => x === 'level' || x === 'station') && !w.some((x) => /^[ctls]\d/.test(x)) ? w : []
  }
  const w = numbered(name), at = w.flatMap((x, i) => (/^\d+[ab]?$/.test(x) ? [{ n: parseInt(x), i }] : []))
  // From II to IV
  const all = at.length === 2 && at[0].n < at[1].n && !w.includes('and') ? Array.from({ length: at[1].n - at[0].n + 1 }, (_, i) => at[0].n + i) : at.map((x) => x.n)
  const known = namesOf(body).filter((x) => numbered(x.text).length)
  return all.flatMap((n) => known.filter((x) => numbered(x.text).includes(String(n))).map((x) => x.title))
}

/** The closest names there are */
export function closest(name: string, bodies: Bodies, only?: Sex, most = 6): string[] {
  const short = letters(name)
  const near = (body: Body) => {
    const same = levels(name, body)
    if (same.length) return same
    // At the L4 level
    const spine = words(name).filter((x) => /^[ctls]\d/.test(x))
    if (spine.length) return spine.flatMap((x) => body.names.find(x)).map((m) => m.title)
    // The search would find such letters in the middle of words
    const full = short ? spelled(short, body) : []
    if (full.length || (short && short.length < 4)) return full
    const good = (q: string) => body.search.find(q, 12).flatMap((h) => (h.type === 'entity' && body.names.find(h.entity.title).length === 1 ? [h.entity.title] : []))
    const all = good(name)
    // Nothing of that name: try it a word at a time, those that are a name by themselves first, then long ones
    if (!all.length) {
      const by = name.split(/[^\p{L}\d]+/u).filter((x) => x.length > 3 && !/^(left|right|lymph|node|nodes|nerve|artery|vein|bone|muscle|gland)$/i.test(x)).sort((a, b) => b.length - a.length)
      const alone = by.flatMap((w) => {
        const f = body.names.find(w)
        return f.length === 1 ? [f[0].entity.title] : []
      })
      all.push(...alone, ...by.flatMap(good))
    }
    return all
  }
  return [...new Set(only ? near(bodies[only]) : [...near(bodies.male), ...near(bodies.female)])].slice(0, most)
}

/** `only`: the body that was looked at, if there is a choice */
export function sayUnknown(name: string, bodies: Bodies, only?: Sex): string {
  if (only && bodies[otherOf(only)].names.find(name).length) return `"${name}": only the ${otherOf(only)} body has this name, and the body asked for is ${only}.`
  const hint = hintFor(name), found = findingIn(name), list = (all: string[]) => all.map((n) => `"${n}"`).join(', ')
  if (hint) return `"${name}": not a name in this body. ${hint}`
  if (found) {
    // What else the words say, such as `meniscal` in `meniscal tear`
    const near = closest(name.replace(new RegExp(found, 'i'), ' '), bodies, only, 4)
    return `"${name}": a finding, and not a structure. Write it in front of the structure that it is in, such as "${found} = <structure>".${near.length ? ` That may be ${list(near)}.` : ''}`
  }
  const near = closest(name, bodies, only), mean = near.length ? ` Do you mean ${list(near)}?` : ''
  if (letters(name)) return `"${name}": not known by these letters.${mean} Give the name in full.`
  return `"${name}": ${(only ? [only] : SEXES).some((s) => bodies[s].names.shared(name)) ? 'several structures go by this name.' : 'not a name in this body.'}${mean}`
}

export const saySnag = (s: Snag, bodies: Bodies, on: Sex) => (s.kind === 'unknown' ? sayUnknown(s.part, bodies, on) : s.text)

/** The one side that all of it is on */
const sideOf = (d: Drained) => (d.areas[0]?.side && d.areas.every((a) => a.side === d.areas[0].side) ? SIDES[d.areas[0].side] : null)

export const sayAreas = (d: Drained) => d.areas.map((a) => {
  const twice = a.side && d.areas.some((b) => b.name === a.name && b.side !== a.side)
  return `${a.name}${twice ? ` (${SIDES[a.side!]})` : ''}: ${amount(a.share)}`
})

/** What the body leaves out once something is removed, and what is named twice */
export function after({ items, leaving }: Pick<Told, 'items' | 'leaving'>): { gone: string[]; twice: string[] } {
  const whole = (i: Item) => !i.spot && !i.size, bare = (i: Item) => nameOf({ ...i, label: undefined, size: undefined, known: undefined })
  const gone = [...leaving].sort(([a], [b]) => STATES.indexOf(a.state) - STATES.indexOf(b.state)).map(([i, c]) => (i !== c ? `${i.label ?? bare(i)}, along with ${c.size ? 'what is cut out there' : `the ${lower(bare({ ...c, side: undefined }))}`}` : i.size ? `${i.label ?? 'The finding'} of ${cm(i.size)}. ${bare(i)}: the rest of it stays` : i.spot ? `${bare(i)}, but not the rest of the ${lower(i.entity.title)}` : bare(i)))
  const twice = items.flatMap((i, k) => items.slice(k + 1).filter((j) => whole(i) && whole(j) && i.state !== j.state && i.parts.some((p) => j.parts.includes(p))).map((j) => {
    const [first, last] = STATES.indexOf(i.state) < STATES.indexOf(j.state) ? [i, j] : [j, i]
    return bare(first) === bare(last) ? `${bare(first)} is there as "${first.state}" and as "${last.state}". The body draws it as "${first.state}".`
      : `${bare(last)} ("${last.state}") is part of ${bare(first)} ("${first.state}"), and only the latter shows. If the whole of it is diseased, say that in the note of ${bare(first)} and leave the other out.`
  }))
  return { gone, twice }
}

/** Everything that the link shows, as a list */
export function sayCase(told: Told): string {
  const { value, items, drained: d } = told, lines = [value.title]
  const wide = Math.max(...items.map((i) => FATES[i.state][value.when].length)) + 3
  for (const f of STATES) {
    const own = items.filter((i) => i.state === f)
    own.forEach((i, k) => lines.push(`  ${(k ? '' : FATES[f][value.when]).padEnd(wide)}${nameOf(i)}`))
  }
  lines.push('', sayBody(told))
  const { gone, twice } = after(told)
  if (gone.length) lines.push('', `Gone in the view "${value.when === 'planned' ? 'Afterwards' : 'Now'}":`, ...gone.map((g) => `  ${g}`))
  if (d) lines.push('', `What drains through the nodes that are removed, on this body${sideOf(d) ? `, all of it on the ${sideOf(d)}` : ''}:`, ...sayAreas(d).map((a) => `  ${a}`))
  if (twice.length) lines.push('', 'Named twice:', ...twice.map((t) => `  ${t}`))
  return lines.join('\n')
}

// ---- One structure ----

/** Its other names, without those of places on it */
function othersOf(e: Entity, atlas: Atlas): string[] {
  const places = new Set(atlas.content.places.flatMap((p) => (p.on === e.name ? [p.n, ...(p.also ?? [])] : [])))
  return e.also.filter((x) => !places.has(x))
}

const KIND: Partial<Record<Kind, string>> = { 'Tendon and fascia': 'tendon or fascia', Joint: 'joint, ligament or cartilage', Skin: 'region of the skin' }
const kindOf = (e: Entity) => (wordFor(e) === e.kind && KIND[e.kind]) || lower(wordFor(e))

const lower = (s: string) => (/^.[A-Z0-9/]/.test(s) ? s : s[0].toLowerCase() + s.slice(1))

/** `only`: it is in this body alone, or is something else in the other */
export async function sayEntity(found: Match, body: Body, only?: Sex): Promise<string> {
  const { atlas } = body, { entity: e, spot } = found, side = found.side === 'right' ? 'r' : 'l'
  const about = body.about(e), m = e.muscle, lines: string[] = []
  const paired = atlas.paired(e)
  if (spot) lines.push(`${found.title}: a place on this structure:`)
  lines.push(`${e.title} (${e.group ? 'group, ' : ''}${kindOf(e)}${paired ? ', one on each side' : ''}${only ? `, ${only} body` : ''})`)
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
    if (d) lines.push(`What drains through ${nodes.length > 1 ? 'them' : 'it'}${sideOf(d) ? `, on the ${sideOf(d)}` : ''}:`, ...sayAreas(d).map((a) => `  ${a}`))
  }
  const place = spot && 'ball' in spot ? { at: [...body.carry(Float32Array.from([spot.ball[0] * (found.side === 'right' ? -1 : 1), spot.ball[1], spot.ball[2], 0]))], r: spot.r } : null
  const near = await nearby(parts, place, body), where = `close to ${place ? 'that place' : 'it'}${paired || (place && found.side) ? ` on the ${SIDES[side]}` : ''}, on the ${atlas.sex} body`
  for (const [what, sort] of [['Nerves', ['nerve']], ['Vessels', ['artery', 'vein']], ['Organs', ['organ', 'heart']]] as const) {
    const own = near.filter((n) => (sort as readonly string[]).includes(n.sort)), most = 16
    if (own.length) lines.push(`${what} ${where}: ${own.slice(0, most).map(({ name, mm }) => `${name} (${mm < 0.5 ? 'touches' : `${Math.max(1, Math.round(mm))} mm`})`).join(', ')}${own.length > most ? ` and ${own.length - most} more` : ''}`)
  }
  return lines.join('\n')
}

/** Vessels, nerves and organs within a centimetre: from the list for what has a surface, and else along the lines */
async function nearby(parts: number[], place: { at: number[]; r: number } | null, body: Body): Promise<{ name: string; sort: string; mm: number }[]> {
  // Neither the other one of a pair nor another piece of the same organ
  const { atlas } = body, ways = await body.ways(), own = new Set(parts.map((i) => atlas.raw(i).n))
  const out = new Map<string, { name: string; sort: string; mm: number }>()
  const put = (i: number, mm: number) => {
    const e = atlas.of(i)
    if (e && !own.has(atlas.raw(i).n) && mm < (out.get(e.title)?.mm ?? 11)) out.set(e.title, { name: e.title, sort: atlas.system[i], mm })
  }
  if (!place) for (const i of parts) for (const [q, mm] of body.near(i)) put(q, mm)
  const lines = place ? [place] : parts.flatMap((i) => ways.course(i))
  if (lines.length) atlas.system.forEach((s, i) => {
    if (!/^(artery|vein|nerve)$/.test(s) || atlas.raw(i).n === 'Motor branch') return
    let least = 1
    for (const { at: [x, y, z], r } of ways.course(i)) for (const l of lines) least = Math.min(least, Math.hypot(x - l.at[0], y - l.at[1], z - l.at[2]) - r - l.r)
    if (least < 0.01) put(i, Math.max(0, least * 1000))
  })
  return [...out.values()].sort((a, b) => a.mm - b.mm)
}

// ---- Lists of names ----

/** File of names, what it holds, and which kinds of structure those are */
export const LISTS: [file: string, title: string, kinds: Kind[]][] = [
  ['muscles', 'Muscles, tendons and fasciae', ['Muscle', 'Tendon and fascia']], ['bones', 'Bones', ['Bone']], ['joints', 'Joints, ligaments, discs and menisci', ['Joint']],
  ['arteries', 'Arteries', ['Artery']], ['veins', 'Veins', ['Vein']], ['nerves', 'Nerves', ['Nerve']], ['brain', 'Brain, spinal cord, eye', ['Brain and senses']], ['organs', 'Organs and heart', ['Organ', 'Heart']],
  ['lymph', 'Lymph nodes and vessels', ['Lymph']], ['fat', 'Fat', ['Fat']], ['skin', 'Regions of the skin', ['Skin']],
]

/** What only one of the bodies has says so, unless one is asked for */
export function sayList(kinds: Kind[], bodies: Bodies, only?: Sex): string {
  const rows = new Map<string, { e: Entity; body: Body; own: Sex[] }>()
  for (const sex of only ? [only] : (['male', 'female'] as const)) for (const e of bodies[sex].atlas.entities) if (kinds.includes(e.kind)) {
    const row = rows.get(e.title)
    if (row) row.own.push(sex)
    else rows.set(e.title, { e, body: bodies[sex], own: [sex] })
  }
  return [...rows.values()].sort((a, b) => a.e.title.localeCompare(b.e.title, 'en', { numeric: true })).map(({ e, body: { atlas }, own }) => {
    const here = atlas.content.places.filter((p) => p.on === e.name), also = othersOf(e, atlas)
    const marks = [...(atlas.paired(e) ? ['left, right'] : []), ...(!only && own.length === 1 ? [`${own[0]} body`] : [])]
    return `${e.title}${marks.length ? ` [${marks.join('; ')}]` : ''}${also.length ? `: ${also.map(lower).join('; ')}` : ''}${here.length ? `\n  Places on it: ${here.map((p) => p.n).join('; ')}` : ''}`
  }).join('\n')
}
