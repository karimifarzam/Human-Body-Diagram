// What a connected agent can call, described so that a small local model gets it right as well.
import type { Sex } from '../src/body/atlas.ts'
import { clean, fateOf, quick, sideOf, STATES } from '../src/case/format.ts'
import { find, guide, info, list, NOTICE, openLink, readLink, show, type Answer } from './answers.ts'
import { LISTS } from './say.ts'

type Schema = { type: string; description?: string; enum?: readonly string[]; items?: Schema; properties?: Record<string, Schema>; required?: string[]; additionalProperties?: boolean }
export interface Ability {
  name: string
  title: string
  description: string
  inputSchema: Schema & { type: 'object' }
  run(args: Record<string, unknown>): Promise<Answer> | Answer
}

/** For the agent, before it calls anything */
export const ABOUT = `Shows medical reports, diagnoses and planned operations on a 3D human body. show_report turns a list of structures into a link that opens in the browser, with what is removed, repaired, affected or close by marked on the body.
Mark as removed, repaired or affected only what the report says. What you add yourself is "risk" or "landmark", and you say so. Take sides from the report: left is always the person's own left. Ask if a side is missing. Leave out names, dates of birth, hospitals and record numbers. Give no outlook, no odds and no advice about treatment.
Give the person the link exactly as it came, on a line of its own, and say in a few sentences what they will see. It is a typical body, not a picture of theirs. Nothing is sent anywhere: the link itself holds what you wrote, so whoever has the link can read it.
Read read_guide before the first report, unless there is little room: it has the rules, names that work and a table of common operations.`

const body: Schema = { type: 'string', enum: ['female', 'male', 'unknown'], description: 'Whose body. Unknown unless the report or the person says so.' }
const object = (properties: Record<string, Schema>, ...required: string[]) => ({ type: 'object' as const, properties, required, additionalProperties: false })

const str = (x: unknown) => (typeof x === 'string' || typeof x === 'number' ? String(x).trim() : '')
/** Small models write lists as text, or a single thing where a list is asked for */
function listOf(x: unknown): unknown[] {
  if (typeof x === 'string' && /^\s*[[{]/.test(x)) try { return listOf(JSON.parse(x)) } catch { /* then it is a name */ }
  return Array.isArray(x) ? x : x === undefined || x === null || x === '' ? [] : [x]
}
const filled = (o: object) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== null && v !== undefined && !(typeof v === 'string' && NOTHING.test(v))))
/** One item as it was meant: `left kidney, upper, 2 cm` may stand as one name, the way the guide writes it for short,
 *  and the side where the place belongs */
function meant(x: unknown): unknown {
  if (!x || typeof x !== 'object') return x
  const { part, at, ...rest } = filled(x) as Record<string, unknown>
  const i = typeof part === 'string' && part.includes(',') ? { ...quick(part), ...(at ? { at } : {}), ...rest } as Record<string, unknown> : { part, ...(at ? { at } : {}), ...rest }
  if (typeof i.label === 'string' && typeof i.part === 'string' && i.part.toLowerCase().includes(i.label.toLowerCase())) delete i.label
  // Without a number it says nothing
  if (typeof i.size === 'string' && !/\d/.test(i.size)) delete i.size
  const side = sideOf(i.at)
  if (side && (!i.side || sideOf(i.side) === side)) {
    i.side = side
    delete i.at
  }
  return i
}
/** What a model writes that has to fill in every field */
const NOTHING = /^\s*(none|null|n\/?a|not (given|known|applicable|specified|mentioned)|unknown|undefined|unspecified|-+)?\s*$/i
function sexOf(x: unknown): Sex | undefined {
  if (NOTHING.test(str(x))) return undefined
  const it = clean({ body: x, items: [] }).value.body
  if (!it) throw new Error(`"body" is "${str(x)}". Use female or male, or leave it out.`)
  return it
}

/** `here`: the agent works on the person's own computer, so a link can be opened in their browser */
export const abilities = (here: boolean): Ability[] => [
  {
    name: 'show_report',
    title: 'Show a report on the body',
    description: 'Makes a link to a 3D body with the structures of a medical report marked. Returns the link and what the person will see: check that against the report, sides above all. If a name is not known or a side is missing, there is no link yet, and the answer says what to correct. For example, a planned removal of half the thyroid gland because of a lump has these items: [{"part": "left lobe of thyroid gland", "state": "affected", "label": "Lump", "size": "2.3 cm"}, {"part": "left lobe of thyroid gland", "state": "removed"}, {"part": "recurrent laryngeal nerve", "side": "left", "state": "risk"}]',
    inputSchema: object({
      title: { type: 'string', description: 'What this is about, in a few plain words' },
      note: { type: 'string', description: 'One to three sentences on the whole' },
      when: { type: 'string', enum: ['planned', 'done', 'now'], description: 'planned: an operation ahead. done: one that is over. now: no operation.' },
      body,
      items: {
        type: 'array', description: 'One item for each structure that matters: where the problem is, everything that is taken out or repaired, and what lies close by. Nothing that the report calls normal. Leave out fields that the report says nothing about.',
        items: object({
          part: { type: 'string', description: 'The structure in English or Latin, such as "gallbladder", "L5/S1 disc", "axillary level II nodes"' },
          side: { type: 'string', enum: ['left', 'right', 'both'], description: 'The person\'s own side. Needed for whatever exists twice.' },
          state: { type: 'string', enum: STATES, description: 'removed: taken out. repaired: mended, replaced or fused. affected: where the problem is. risk: stays, but lies close by. landmark: stays, for orientation.' },
          at: { type: 'string', description: 'Where on the structure, such as "upper outer", "lower", "back", or "2 o\'clock 5 cm from the nipple" on a breast' },
          size: { type: 'string', description: 'How big the finding itself is, such as "14 mm", and never a distance. Drawn as a ball: only for a tumour, cyst, stone or the like.' },
          label: { type: 'string', description: 'What the finding is called, such as "Fracture" or "Lump"' },
          note: { type: 'string', description: 'One plain sentence about it, in the person\'s language' },
        }, 'part', 'state'),
      },
      ...(here && { open: { type: 'boolean', description: 'Also open the link in the browser of this computer' } }),
    }, 'title', 'items'),
    async run({ open, items, ...rest }) {
      const all = listOf(items).map(meant), { ok, link, what, snags, json: { when } } = await show({ ...filled(rest), items: all })
      if (!ok) return { ok, text: `There is no link yet. Call show_report again now with this corrected, and leave out what cannot be corrected:\n${snags.map((s) => `- ${s}`).join('\n')}` }
      if (here && (open === true || open === 'true')) openLink(link!, () => {})
      // An operation that does nothing is one of which something was forgotten
      const lacks = when !== 'now' && !all.some((i) => /^(removed|repaired)$/.test(fateOf((i as { state?: unknown })?.state) ?? ''))
      return { ok, text: `${link}\n\n${what}${lacks ? '\n\nCheck: nothing is marked as removed or repaired. If the report says what the operation takes out or mends, add an item for each and call show_report again.' : ''}\n\n${NOTICE}` }
    },
  },
  {
    name: 'find_names',
    title: 'Look up names',
    description: 'Tells whether words from a report are structures of this body, and which. For a word that is not known it suggests others. Use it for every name that is not plain anatomy.',
    inputSchema: object({ names: { type: 'array', items: { type: 'string' }, description: 'Such as ["level II axillary nodes", "gallbladder"]' }, body }, 'names'),
    run({ names, body }) {
      const all = listOf(names).map(str).filter(Boolean)
      return all.length ? find(all.slice(0, 100), sexOf(body)) : { ok: false, text: 'Give "names", such as ["gallbladder"].' }
    },
  },
  {
    name: 'describe_structure',
    title: 'Describe a structure',
    description: 'What a muscle, bone, joint, vessel, nerve, organ or group of lymph nodes is, what runs close to it, what drains through it, and a link that shows it on the 3D body.',
    inputSchema: object({ name: { type: 'string', description: 'Such as "left axillary level II nodes" or "levator scapulae"' }, body }, 'name'),
    run: ({ name, body }) => (str(name) ? info(str(name), sexOf(body)) : { ok: false, text: 'Give "name", such as "gallbladder".' }),
  },
  {
    name: 'list_names',
    title: 'List all names',
    description: 'All names of one kind of structure. Long: use find_names if you look for one.',
    inputSchema: object({ group: { type: 'string', enum: LISTS.map(([f]) => f) }, body }, 'group'),
    run: ({ group, body }) => (str(group) ? list(str(group), sexOf(body)) : { ok: false, text: `Give "group": ${LISTS.map(([f]) => f).join(', ')}.` }),
  },
  {
    name: 'read_link',
    title: 'Read a link',
    description: 'The report that a link of this body holds, as JSON, to change it and call show_report again.',
    inputSchema: object({ link: { type: 'string' } }, 'link'),
    run: ({ link }) => readLink(str(link)),
  },
  {
    name: 'read_guide',
    title: 'How to turn a report into a view',
    description: 'The full guide: how to decide what is removed, affected or close by, names that work, and what common operations take out. Read it once before the first report.',
    inputSchema: object({}),
    run: () => ({ ok: true, text: guide('AGENTS') }),
  },
]

/** As chat APIs take them, for a program that runs a model itself */
export const functions = (all: Ability[]) => all.map(({ name, description, inputSchema }) => ({ type: 'function', function: { name, description, parameters: inputSchema } }))

/** Never throws: whatever goes wrong is told to the agent, which can then do better */
export async function call(all: Ability[], name: string, args: unknown): Promise<Answer | undefined> {
  const it = all.find((a) => a.name === name)
  if (!it) return undefined
  try {
    const given = typeof args === 'string' && args.trim() ? JSON.parse(args) : (args || {})
    if (typeof given !== 'object' || Array.isArray(given)) throw new Error('Give the arguments as a JSON object.')
    return await it.run(given as Record<string, unknown>)
  } catch (e) {
    return { ok: false, text: (e as Error).message }
  }
}
