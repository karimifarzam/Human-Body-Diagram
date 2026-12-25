// Puts the tool where assistants look for skills, and takes it out again.
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'

const NAME = 'human-body'
/** Where agents that are told about the tool by hand find it. It stays there, so they start fast and without a network. */
const HOME = () => join(homedir(), '.human-body')
/** What belongs to the tool, beside its instructions */
const FILES = ['human-body.mjs', 'package.json', 'data', 'GUIDE.md', 'AGENTS.md', 'NOTICE.txt']

/** Claude Code reads `.claude/skills`; Codex, Antigravity and others share `.agents/skills` */
function places(args: string[]): { path: string; who: string }[] {
  const at = args.indexOf('--dir')
  if (at >= 0) {
    if (!args[at + 1]) throw new Error('--dir needs a folder.')
    return [{ path: join(resolve(args[at + 1]), NAME), who: 'the folder you named' }]
  }
  const root = args.includes('--project') ? process.cwd() : homedir()
  return [{ path: join(root, '.claude/skills', NAME), who: 'Claude Code' }, { path: join(root, '.agents/skills', NAME), who: 'Codex, Antigravity and others' }]
}

/** Never touch a skill of the same name that is not this tool */
function mine(path: string): boolean {
  if (!existsSync(path)) return true
  try {
    return readFileSync(join(path, 'human-body.mjs'), 'utf8').includes('human-body: see a medical report on a 3D body')
  } catch {
    return false
  }
}

function copy(from: string, to: string) {
  rmSync(to, { recursive: true, force: true })
  mkdirSync(to, { recursive: true })
  for (const f of FILES) cpSync(join(from, f), join(to, f), { recursive: true })
}

export function install(from: string, args: string[]): string {
  if (!existsSync(join(from, 'SKILL.md'))) throw new Error('Run "install" from the packed tool, not from its source.')
  const done = places(args).map(({ path, who }) => {
    if (!mine(path)) return `${path} holds something else and was left alone.`
    // Running from the very folder that would be replaced
    if (resolve(path) === resolve(from)) return `${path} is this copy already.`
    copy(from, path)
    const tool = join(path, 'human-body.mjs')
    writeFileSync(join(path, 'SKILL.md'), readFileSync(join(from, 'SKILL.md'), 'utf8').replaceAll('{TOOL}', `node ${/[^\w./:\\-]/.test(tool) ? JSON.stringify(tool) : tool}`))
    return `${who}: ${path}`
  })
  return `Installed.\n${done.map((d) => `  ${d}`).join('\n')}\n\nStart your assistant anew, give it a report and say: show this on the body.`
}

/** Puts the tool in one place and says how each kind of agent program is told about it */
export function connect(from: string): string {
  const to = HOME()
  if (!existsSync(join(from, 'SKILL.md')) && resolve(from) !== resolve(to)) throw new Error('Run "connect" from the packed tool, not from its source.')
  if (!mine(to)) throw new Error(`${to} holds something else and was left alone.`)
  if (resolve(from) !== resolve(to)) copy(from, to)
  // Programs with windows often do not know the path that a terminal has, so node is named in full
  const node = process.execPath, tool = join(to, 'human-body.mjs'), quoted = (s: string) => (/[^\w./:\\-]/.test(s) ? JSON.stringify(s) : s), run = `${quoted(node)} ${quoted(tool)}`
  return `The tool is in ${to} now. It works without a network connection and sends nothing anywhere.

Programs with a list of MCP servers, such as LM Studio, Cursor or Claude Desktop: add this entry
${JSON.stringify({ mcpServers: { [NAME]: { command: node, args: [tool, 'mcp'] } } }, null, 2)}
If a program asks for a command instead, it is
  ${run} mcp

Programs with a command for it
  claude mcp add --scope user ${NAME} -- ${run} mcp
  codex mcp add ${NAME} -- ${run} mcp
  gemini mcp add --scope user ${NAME} ${run} mcp
  code --add-mcp ${JSON.stringify(JSON.stringify({ name: NAME, command: node, args: [tool, 'mcp'] }))}

Programs that want an address, such as Open WebUI or n8n: keep this running and enter what it prints
  ${run} serve

Your own program around a model, for example with Ollama, llama.cpp or vLLM: hand these functions to the model, and run what it asks for
  ${run} tools
  ${run} call show_report '{"title": "…", "items": [{"part": "gallbladder", "state": "removed"}]}'

Then give your agent a report and say: show this on the body.`
}

export function uninstall(args: string[]): string {
  const all = [...places(args), ...(args.length ? [] : [{ path: HOME() }])]
  const done = all.flatMap(({ path }) => {
    if (!existsSync(path)) return []
    if (!mine(path)) return [`${path} holds something else and was left alone.`]
    rmSync(path, { recursive: true })
    return [`${path} is gone.`]
  })
  return done.join('\n') || 'It was not installed.'
}
