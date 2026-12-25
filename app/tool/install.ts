// Puts the tool where assistants look for skills, and takes it out again.
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'

const NAME = 'human-body'
/** What belongs to the tool, beside its instructions */
const FILES = ['human-body.mjs', 'data', 'GUIDE.md', 'NOTICE.txt']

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

export function install(from: string, args: string[]): string {
  if (!existsSync(join(from, 'SKILL.md'))) throw new Error('Run "install" from the packed tool, not from its source.')
  const done = places(args).map(({ path, who }) => {
    if (!mine(path)) return `${path} holds something else and was left alone.`
    // Running from the very folder that would be replaced
    if (resolve(path) === resolve(from)) return `${path} is this copy already.`
    rmSync(path, { recursive: true, force: true })
    mkdirSync(path, { recursive: true })
    for (const f of FILES) cpSync(join(from, f), join(path, f), { recursive: true })
    const tool = join(path, 'human-body.mjs')
    writeFileSync(join(path, 'SKILL.md'), readFileSync(join(from, 'SKILL.md'), 'utf8').replaceAll('{TOOL}', `node ${/[^\w./:\\-]/.test(tool) ? JSON.stringify(tool) : tool}`))
    return `${who}: ${path}`
  })
  return `Installed.\n${done.map((d) => `  ${d}`).join('\n')}\n\nStart your assistant anew, give it a report and say: show this on the body.`
}

export function uninstall(args: string[]): string {
  const done = places(args).flatMap(({ path }) => {
    if (!existsSync(path)) return []
    if (!mine(path)) return [`${path} holds something else and was left alone.`]
    rmSync(path, { recursive: true })
    return [`${path} is gone.`]
  })
  return done.join('\n') || 'It was not installed.'
}
