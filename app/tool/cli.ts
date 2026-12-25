#!/usr/bin/env node
// human-body: shows what a medical report says on a 3D body. Works without a network connection: what a report
// says goes into a link, and only the person who opens the link sees it.
import { spawn } from 'node:child_process'
import { existsSync, readFileSync, realpathSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { deflateRawSync, inflateRawSync } from 'node:zlib'
import type { Sex } from '../src/body/atlas.ts'
import { clean, LIMITS, plain, quick, read as readHash, STATES, wrap, type Case } from '../src/case/format.ts'
import { sided } from '../src/case/resolve.ts'
import { openBodies, type Bodies } from './data.ts'
import { install, uninstall } from './install.ts'
import { after, closest, LISTS, meant, nameOf, sayAreas, sayCase, sayEntity, sayList, saySnag, sayUnknown, tell } from './say.ts'

/** Where the body is. Another copy of the site can be named with --site or HUMAN_BODY_SITE. */
const SITE = process.env.HUMAN_BODY_SITE || 'https://farzamkarimi.com/projects/human-body/'
const HERE = dirname(realpathSync(fileURLToPath(import.meta.url)))

const HELP = `human-body: see a medical report on a 3D body

  show [file]          Make a link from a case. The case is JSON, from a file or from standard input ("-").
                       Or give the items one by one, in the order you like:
      --title <text>   --note <text>   --when planned|done|now   --body female|male
      --removed, --repaired, --affected, --risk, --landmark  "<name>[, side][, place][, size][: note]"
      --open           open the link in the browser
      --anyway         make the link even if some names are not known
      --json           answer in JSON
  find <name> ...      Is this word from a report known here, and as what?
  info <name>          What a structure is, what drains through it, what runs close to it
  list [group]         All names: ${LISTS.map(([f]) => f).join(', ')}
                       These three look at both bodies. Add --body female or --body male for one of them.
  read <link>          The case that a link holds, as JSON, to change it
  guide                How to turn a report into a case, for assistants. Read this first.
  install              Add this tool to Claude Code, Codex and Antigravity as a skill
  uninstall            Take it out again

Example
  human-body show --title "Left armpit" --removed "left axillary level I nodes" \\
    --removed "left axillary level II nodes" --risk "left long thoracic nerve" --open

This program sends nothing anywhere. The link itself holds what you write, so leave out names and dates of birth.`

const read = (hash: string) => readHash(hash, async (b) => inflateRawSync(b, { maxOutputLength: LIMITS.bytes }).toString())

const say = (s: string) => process.stdout.write(s + '\n')
// Whoever reads the answer may stop after the first line
process.stdout.on('error', (e: NodeJS.ErrnoException) => process.exit(e.code === 'EPIPE' ? 0 : 1))
const stop = (s: string, code = 1): never => {
  process.stderr.write(s + '\n')
  process.exit(code)
}

let bodies: Bodies | undefined
const both = () => (bodies ??= openBodies([join(HERE, 'data'), join(HERE, '../public/atlas')].find((d) => existsSync(d))!))

/** Takes `--body female` out of what was typed */
function choice(args: string[]): { only?: Sex; rest: string[] } {
  const at = args.findIndex((a) => /^--body(=|$)/.test(a))
  if (at < 0) return { rest: args }
  const [, said] = args[at].split('='), only = clean({ body: said ?? args[at + 1], items: [] }).value.body
  if (!only) stop('--body needs "female" or "male".', 2)
  return { only, rest: args.filter((_, i) => i !== at && (said !== undefined || i !== at + 1)) }
}

function openLink(url: string) {
  const [cmd, args] = process.platform === 'darwin' ? ['open', [url]] : process.platform === 'win32' ? ['rundll32', ['url.dll,FileProtocolHandler', url]] : ['xdg-open', [url]]
  spawn(cmd as string, args as string[], { stdio: 'ignore', detached: true }).on('error', () => process.stderr.write('No browser could be opened here. Open the link yourself.\n')).unref()
}

function input(file: string | undefined): unknown {
  if (!file && process.stdin.isTTY) stop('Give a file with a case, or its items one by one. See "human-body --help".', 2)
  let text = ''
  try {
    text = readFileSync(!file || file === '-' ? 0 : file, 'utf8')
  } catch {
    stop(`${file} could not be read.`, 2)
  }
  try {
    // As assistants write it: perhaps in a fence, perhaps with a mark in front
    return JSON.parse(text.replace(/^\uFEFF/, '').replace(/^\s*```\w*\n([^]*?)\n```\s*$/, '$1'))
  } catch (e) {
    return stop(`This is not valid JSON: ${(e as Error).message}`, 2)
  }
}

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

async function show(argv: string[]) {
  const text = { type: 'string' } as const, on = { type: 'boolean' } as const, many = { type: 'string', multiple: true } as const
  const { values: v, positionals, tokens } = parseArgs({
    args: argv, allowPositionals: true, tokens: true,
    options: { title: text, note: text, when: text, body: text, site: text, open: on, anyway: on, json: on, ...Object.fromEntries(STATES.map((s) => [s, many])) },
  })
  const typed = tokens.flatMap((t) => (t.kind === 'option' && (STATES as readonly string[]).includes(t.name) ? [{ ...quick(t.value ?? ''), state: t.name }] : []))
  const given = typed.length ? {} : input(positionals[0])
  const head = Object.fromEntries((['title', 'note', 'when', 'body'] as const).flatMap((k) => (v[k] ? [[k, v[k]]] : [])))
  const { value, problems } = clean({ ...(Array.isArray(given) ? { items: given } : (given as object)), ...head, ...(typed.length && { items: typed }) })
  if (v.body && !value.body) problems.push(`--body needs "female" or "male", not "${v.body}".`)
  const told = await tell(value, both())
  const snags = [...problems, ...told.snags.map((s) => saySnag(s, both(), told.body))]
  const good = told.items.length > 0 && (!snags.length || !!v.anyway)
  // Written down, so that the link opens on that body whatever the person looked at before
  const link = await linkTo({ ...value, ...(told.sure && { body: told.body }) }, String(v.site ?? SITE))
  if (v.json) {
    say(JSON.stringify({
      ...(good && { link }), title: value.title, when: value.when, body: told.sure ? told.body : null, problems: snags,
      items: told.items.map((i) => ({ name: nameOf(i), state: i.state, structure: i.entity.title, ...(i.note && { note: i.note }) })),
      ...(told.drained && { drains: sayAreas(told.drained) }), ...after(told),
    }, null, 2))
    if (!good) process.exitCode = 1
    return
  }
  if (!good) {
    if (told.items.length) process.stderr.write(sayCase(told) + '\n\n')
    stop(`There is no link yet, because:\n${snags.map((s) => `- ${s}`).join('\n')}\n\nCorrect these, or add --anyway to leave out what is not known.`)
  }
  say(`${link}\n\n${sayCase(told)}`)
  if (value.when === 'planned' && !v.when && !(given as { when?: unknown }).when) say('\nIt is told as an operation ahead, because nothing says when. If it is over, add --when done.')
  if (snags.length) say(`\nLeft out or unclear:\n${snags.map((s) => `- ${s}`).join('\n')}`)
  say('\nA typical body, not the person\'s own. The link holds everything above, and whoever has it can read it.')
  if (v.open) openLink(link)
}

function find(args: string[]) {
  const { only, rest: terms } = choice(args)
  if (!terms.length) stop('What should I look for? For example: human-body find "gallbladder"', 2)
  let some = false
  for (const t of terms) {
    const all = meant(t, both(), only)
    some ||= !!all.length
    if (!all.length) say(sayUnknown(t, both(), only))
    for (const { sex, body: { atlas }, found } of all) for (const m of found) {
      const where = m.spot ? ` (a place on ${m.entity.title})` : m.title !== m.entity.title ? ` (part of ${m.entity.title})` : ''
      const which = !sex || only ? '' : all.length > 1 ? ` in the ${sex} body` : `, which only the ${sex} body has`
      say(`"${t}": ${m.title}${where}${which}${m.side ? (/^(left|right) /i.test(m.title) ? '' : `, ${m.side}`) : sided(m, atlas) ? '. There is one on each side: give "side".' : ''}`)
    }
  }
  if (!some) process.exitCode = 1
}

async function info(args: string[]) {
  const { only, rest } = choice(args), t = rest.join(' ')
  if (!t) stop('Which structure? For example: human-body info "left axillary level II nodes"', 2)
  const all = meant(t, both(), only)
  if (!all.length) stop(sayUnknown(t, both(), only) + (closest(t, both(), only).length ? '' : ' "human-body list" shows all names.'))
  const out: string[] = []
  for (const { sex, body, found } of all) for (const m of found) out.push(await sayEntity(m, body, sex))
  say(out.join('\n\n'))
}

function list(args: string[]) {
  const { only, rest: [group] } = choice(args)
  if (!group) return say(LISTS.map(([f, title]) => `${f.padEnd(10)}${title}`).join('\n') + '\n\nFor example: human-body list lymph')
  const l = LISTS.find(([f]) => f === group.toLowerCase())
  if (!l) stop(`There is no list "${group}". There are: ${LISTS.map(([f]) => f).join(', ')}.`, 2)
  say(sayList(l![2], both(), only))
}

async function readLink([link = '']: string[]) {
  const got = await read(link.slice(link.indexOf('#') + 1)).catch(() => null)
  if (!got) return stop('This link holds no case, or a part of it is missing.')
  say(JSON.stringify({ ...got.value, items: got.value.items.map((i) => ({ ...i, ...(i.size && { size: `${Number(i.size.toFixed(2))} cm` }) })) }, null, 2))
}

const guide = () => say(readFileSync([join(HERE, 'GUIDE.md'), join(HERE, 'guide.md')].find((f) => existsSync(f))!, 'utf8').trim().replace('{TOOL}', `node "${realpathSync(fileURLToPath(import.meta.url))}"`))

const [command = 'help', ...rest] = process.argv.slice(2)
const COMMANDS: Record<string, () => unknown> = {
  show: () => show(rest), find: () => find(rest), info: () => info(rest), list: () => list(rest), read: () => readLink(rest), guide,
  install: () => say(install(HERE, rest)), uninstall: () => say(uninstall(rest)),
}
try {
  if (COMMANDS[command]) await COMMANDS[command]()
  else if (/^(help|--help|-h)$/.test(command)) say(HELP)
  else stop(`There is no command "${command}".\n\n${HELP}`, 2)
} catch (e) {
  stop((e as Error).message, 2)
}
