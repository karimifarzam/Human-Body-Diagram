// What the tool can answer. The command line and the connection for other agents say the same.
import { spawn } from 'node:child_process'
import { existsSync, readFileSync, realpathSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { deflateRawSync, inflateRawSync } from 'node:zlib'
import type { Sex } from '../src/body/atlas.ts'
import { clean, LIMITS, plain, read as readHash, wrap, type Case } from '../src/case/format.ts'
import { sided } from '../src/case/resolve.ts'
import { openBodies, type Bodies } from './data.ts'
import { after, closest, LISTS, meant, nameOf, sayAreas, sayCase, sayEntity, sayList, saySnag, sayUnknown, tell } from './say.ts'

/** Where the body is. Another copy of the site can be named with --site or HUMAN_BODY_SITE. */
export const SITE = process.env.HUMAN_BODY_SITE || 'https://farzamkarimi.com/projects/human-body/'
/** The folder that this program is in */
export const HERE = dirname(realpathSync(fileURLToPath(import.meta.url)))

/** `ok`: there is what was asked for. If not, the text says why, and what to do about it. */
export interface Answer { text: string; ok: boolean }

const read = (hash: string) => readHash(hash, async (b) => inflateRawSync(b, { maxOutputLength: LIMITS.bytes }).toString())

let bodies: Bodies | undefined
const both = () => (bodies ??= openBodies([join(HERE, 'data'), join(HERE, '../public/atlas')].find((d) => existsSync(d))!))

/** The case in a link: in plain words if they say all there is to say, or else packed */
async function linkTo(value: Case, site: string): Promise<string> {
  const gist = async (c: Case) => {
    const { items, snags } = await tell(c, both())
    return JSON.stringify([c.title, c.note, c.when, c.body, items.map(({ entity, ...i }) => [entity.index, i]), snags.length])
  }
  const words = plain(value), back = await read(words)
  const same = back !== null && !back.problems.length && (await gist(back.value)) === (await gist(value))
  return new URL('#', site).href + (same ? words : wrap(deflateRawSync(JSON.stringify(value), { level: 9 })))
}

/** Shows a case. `anyway`: with what is known, even if some of it is not. */
export async function show(given: object, { anyway = false, site = SITE } = {}) {
  const { value, problems } = clean(given), said = given as { when?: unknown; body?: unknown }
  if (said.body && !value.body) problems.push(`"body" is "${said.body}". Use female or male.`)
  const told = await tell(value, both())
  const snags = [...problems, ...told.snags.map((s) => saySnag(s, both(), told.body))]
  const ok = told.items.length > 0 && (!snags.length || anyway), what = told.items.length ? sayCase(told) : ''
  // Written down, so that the link opens on that body whatever the person looked at before
  const link = ok ? await linkTo({ ...value, ...(told.sure && { body: told.body }) }, site) : undefined
  return {
    ok, link, what, snags, guessed: value.when === 'planned' && !said.when,
    json: {
      ...(link && { link }), title: value.title, when: value.when, body: told.sure ? told.body : null, problems: snags,
      items: told.items.map((i) => ({ name: nameOf(i), state: i.state, structure: i.entity.title, ...(i.note && { note: i.note }) })),
      ...(told.drained && { drains: sayAreas(told.drained) }), ...after(told),
    },
  }
}

export const NOTICE = 'A typical body, not the person\'s own. The link holds everything above, and whoever has it can read it.'

export function find(terms: string[], only?: Sex): Answer {
  const out: string[] = []
  let some = false
  for (const t of terms) {
    const all = meant(t, both(), only)
    some ||= !!all.length
    if (!all.length) out.push(sayUnknown(t, both(), only))
    for (const { sex, body: { atlas }, found } of all) for (const m of found) {
      const where = m.spot ? ` (a place on ${m.entity.title})` : m.title !== m.entity.title ? ` (part of ${m.entity.title})` : ''
      const which = !sex || only ? '' : all.length > 1 ? ` in the ${sex} body` : `, which only the ${sex} body has`
      out.push(`"${t}": ${m.title}${where}${which}${m.side ? (/^(left|right) /i.test(m.title) ? '' : `, ${m.side}`) : sided(m, atlas) ? '. There is one on each side: give "side".' : ''}`)
    }
  }
  return { text: out.join('\n'), ok: some }
}

export async function info(name: string, only?: Sex): Promise<Answer> {
  const all = meant(name, both(), only)
  if (!all.length) return { text: sayUnknown(name, both(), only) + (closest(name, both(), only).length ? '' : ' The list of names shows all.'), ok: false }
  const out: string[] = []
  for (const { sex, body, found } of all) for (const m of found) out.push(`${await sayEntity(m, body, sex)}\nSee it: ${new URL(`#${(sex ?? only) === 'female' ? 'female-' : ''}${m.entity.slug}`, SITE).href}`)
  return { text: out.join('\n\n'), ok: true }
}

export function list(group?: string, only?: Sex): Answer {
  if (!group) return { text: LISTS.map(([f, title]) => `${f.padEnd(10)}${title}`).join('\n'), ok: true }
  const l = LISTS.find(([f]) => f === group.toLowerCase())
  return l ? { text: sayList(l[2], both(), only), ok: true } : { text: `There is no list "${group}". There are: ${LISTS.map(([f]) => f).join(', ')}.`, ok: false }
}

export async function readLink(link: string): Promise<Answer> {
  const got = await read(link.slice(link.indexOf('#') + 1)).catch(() => null)
  if (!got) return { text: 'This link holds no case, or a part of it is missing.', ok: false }
  return { text: JSON.stringify({ ...got.value, items: got.value.items.map((i) => ({ ...i, ...(i.size && { size: `${Number(i.size.toFixed(2))} cm` }) })) }, null, 2), ok: true }
}

/** How to turn a report into a case. `form`: the guide as it is there for the command line, or for agents that are connected. */
export function guide(form: 'GUIDE' | 'AGENTS'): string {
  const file = [join(HERE, `${form}.md`), join(HERE, 'guide.md')].find((f) => existsSync(f))!
  return readFileSync(file, 'utf8').trim().replace('{TOOL}', `node "${join(HERE, existsSync(join(HERE, 'human-body.mjs')) ? 'human-body.mjs' : 'cli.ts')}"`)
}

/** Opens a link in the person's browser. `trouble`: told if there is none. */
export function openLink(url: string, trouble: () => void) {
  const [cmd, args] = process.platform === 'darwin' ? ['open', [url]] : process.platform === 'win32' ? ['rundll32', ['url.dll,FileProtocolHandler', url]] : ['xdg-open', [url]]
  spawn(cmd as string, args as string[], { stdio: 'ignore', detached: true }).on('error', trouble).unref()
}
