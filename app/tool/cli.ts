#!/usr/bin/env node
// human-body: shows what a medical report says on a 3D body. Works without a network connection: what a report
// says goes into a link, and only the person who opens the link sees it.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parseArgs } from 'node:util'
import type { Sex } from '../src/body/atlas.ts'
import { clean, quick, STATES } from '../src/case/format.ts'
import { abilities, call, functions } from './abilities.ts'
import { find, guide, HERE, info, list, NOTICE, openLink, readLink, show, type Answer } from './answers.ts'
import { isLocal, newToken, overPipe, serve } from './connect.ts'
import { connect, install, uninstall } from './install.ts'
import { LISTS } from './say.ts'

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
  uninstall            Take it out again, and what "connect" put here

For any other agent, local ones included
  connect              Put the tool on this computer and print what to enter in your agent program
  mcp                  Speak the Model Context Protocol over standard input and output
  serve                The same under an address on this computer, also with an OpenAPI description
      --port <number>  7315 if not given
      --host <address> listen on other addresses than this computer's own. Needs a token.
      --token <text>   ask for this token. "auto" makes one up.
      --origin <url>   let web pages from there connect. Those on this computer always can.
  tools                The functions as JSON, in the form that chat APIs take
  call <name> [json]   Run one of them. The arguments are JSON, or come on standard input.

Example
  human-body show --title "Left armpit" --removed "left axillary level I nodes" \\
    --removed "left axillary level II nodes" --risk "left long thoracic nerve" --open

This program sends nothing anywhere. The link itself holds what you write, so leave out names and dates of birth.`

const say = (s: string) => process.stdout.write(s + '\n')
// Whoever reads the answer may stop after the first line
process.stdout.on('error', (e: NodeJS.ErrnoException) => process.exit(e.code === 'EPIPE' ? 0 : 1))
const stop = (s: string, code = 1): never => {
  process.stderr.write(s + '\n')
  process.exit(code)
}

/** Takes `--body female` out of what was typed */
function choice(args: string[]): { only?: Sex; rest: string[] } {
  const at = args.findIndex((a) => /^--body(=|$)/.test(a))
  if (at < 0) return { rest: args }
  const [, said] = args[at].split('='), only = clean({ body: said ?? args[at + 1], items: [] }).value.body
  if (!only) stop('--body needs "female" or "male".', 2)
  return { only, rest: args.filter((_, i) => i !== at && (said !== undefined || i !== at + 1)) }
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

async function showCase(argv: string[]) {
  const text = { type: 'string' } as const, on = { type: 'boolean' } as const, many = { type: 'string', multiple: true } as const
  const { values: v, positionals, tokens } = parseArgs({
    args: argv, allowPositionals: true, tokens: true,
    options: { title: text, note: text, when: text, body: text, site: text, open: on, anyway: on, json: on, ...Object.fromEntries(STATES.map((s) => [s, many])) },
  })
  const typed = tokens.flatMap((t) => (t.kind === 'option' && (STATES as readonly string[]).includes(t.name) ? [{ ...quick(t.value ?? ''), state: t.name }] : []))
  const given = typed.length ? {} : input(positionals[0])
  const head = Object.fromEntries((['title', 'note', 'when', 'body'] as const).flatMap((k) => (v[k] ? [[k, v[k]]] : [])))
  const all = { ...(Array.isArray(given) ? { items: given } : (given as object)), ...head, ...(typed.length && { items: typed }) }
  const { ok, link, what, snags, guessed, json } = await show(all, { anyway: !!v.anyway, ...(v.site ? { site: String(v.site) } : {}) })
  const why = snags.map((s) => `- ${s}`).join('\n')
  if (v.json) {
    say(JSON.stringify(json, null, 2))
    if (!ok) process.exitCode = 1
    return
  }
  if (!ok) {
    if (what) process.stderr.write(what + '\n\n')
    stop(`There is no link yet, because:\n${why}\n\nCorrect these, or add --anyway to leave out what is not known.`)
  }
  say(`${link}\n\n${what}`)
  if (guessed) say('\nIt is told as an operation ahead, because nothing says when. If it is over, add --when done.')
  if (snags.length) say(`\nLeft out or unclear:\n${why}`)
  say(`\n${NOTICE}`)
  if (v.open) openLink(link!, () => process.stderr.write('No browser could be opened here. Open the link yourself.\n'))
}

/** An answer goes out as it is. What is wrong goes where errors go. */
const tellOf = ({ text, ok }: Answer, code = 1) => (ok ? say(text) : stop(text, code))

function findAll(args: string[]) {
  const { only, rest } = choice(args)
  if (!rest.length) stop('What should I look for? For example: human-body find "gallbladder"', 2)
  const { text, ok } = find(rest, only)
  say(text)
  if (!ok) process.exitCode = 1
}

async function infoOn(args: string[]) {
  const { only, rest } = choice(args), t = rest.join(' ')
  if (!t) stop('Which structure? For example: human-body info "left axillary level II nodes"', 2)
  tellOf(await info(t, only))
}

function listOf(args: string[]) {
  const { only, rest: [group] } = choice(args)
  tellOf(list(group, only), 2)
  if (!group) say('\nFor example: human-body list lymph')
}

// ---- For other agents ----

const version = () => {
  try {
    return String(JSON.parse(readFileSync(join(HERE, 'package.json'), 'utf8')).version)
  } catch {
    return '1.0.0'
  }
}

async function serveAt(argv: string[]) {
  const text = { type: 'string' } as const
  const { values: v } = parseArgs({ args: argv, options: { port: text, host: text, token: text, origin: { ...text, multiple: true } } })
  const host = v.host ?? '127.0.0.1', here = isLocal(host), port = Number(v.port ?? 7315)
  if (!Number.isInteger(port) || port < 0 || port > 65535) stop(`"${v.port}" is not a port.`, 2)
  const given = v.token ?? process.env.HUMAN_BODY_TOKEN
  // Whatever others can reach must not be open to all of them
  const token = given === 'auto' || (!given && !here) ? newToken() : given
  const on = await serve(abilities(here), version(), { host, port, token, origins: (v.origin ?? []).map((o) => o.replace(/\/$/, '')) })
  const at = `http://${here ? '127.0.0.1' : host}:${on.port}`
  say(`Ready for agents. Stop it with Ctrl+C.

  ${at}/mcp            for programs that speak the Model Context Protocol
  ${at}/openapi.json   for programs that read OpenAPI, such as Open WebUI
  ${at}/tools          the functions, in the form that chat APIs take
${token ? `\nSend this token with every request, as "Authorization: Bearer ${token}"\n` : ''}
${here ? 'Only programs on this computer can reach it.' : 'Others in your network can reach it if they have the token. What they send is not encrypted on the way.'} It keeps nothing and sends nothing on.`)
}

async function callOne([name = '', json]: string[]) {
  const all = abilities(true)
  const text = json ?? (process.stdin.isTTY ? '{}' : readFileSync(0, 'utf8')), got = await call(all, name, text)
  tellOf(got ?? { ok: false, text: `There is no tool "${name}". There are: ${all.map((a) => a.name).join(', ')}.` }, got ? 1 : 2)
}

const [command = 'help', ...rest] = process.argv.slice(2)
const COMMANDS: Record<string, () => unknown> = {
  show: () => showCase(rest), find: () => findAll(rest), info: () => infoOn(rest), list: () => listOf(rest), read: async () => tellOf(await readLink(rest[0] ?? '')), guide: () => say(guide('GUIDE')),
  install: () => say(install(HERE, rest)), uninstall: () => say(uninstall(rest)),
  connect: () => say(connect(HERE)), mcp: () => overPipe(abilities(true), version()), serve: () => serveAt(rest), tools: () => say(JSON.stringify(functions(abilities(true)), null, 2)), call: () => callOne(rest),
}
try {
  if (Object.hasOwn(COMMANDS, command)) await COMMANDS[command]()
  else if (/^(help|--help|-h)$/.test(command)) say(HELP)
  else stop(`There is no command "${command}".\n\n${HELP}`, 2)
} catch (e) {
  stop((e as Error).message, 2)
}
