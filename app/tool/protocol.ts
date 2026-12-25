// The Model Context Protocol, which agent programs use to connect to tools. Revision 2026-07-28 and later carry
// everything in each request; earlier ones begin with a handshake. This server keeps no state, so it speaks both.
// https://modelcontextprotocol.io/specification/2026-07-28
import { ABOUT, call, type Ability } from './abilities.ts'

const NEW = ['2026-07-28'], OLD = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05']
export const VERSION_KEY = 'io.modelcontextprotocol/protocolVersion'
const INFO_KEY = 'io.modelcontextprotocol/serverInfo'

type Id = string | number | null
export interface Reply { jsonrpc: '2.0'; id: Id; result?: unknown; error?: { code: number; message: string; data?: unknown } }
interface Request { id?: unknown; method?: unknown; params?: Record<string, unknown> }

export const refuse = (id: unknown, code: number, message: string, data?: unknown): Reply => ({ jsonrpc: '2.0', id: typeof id === 'string' || typeof id === 'number' ? id : null, error: { code, message, ...(data !== undefined && { data }) } })
export const known = (version: string) => NEW.includes(version) || OLD.includes(version)
/** The version that a request names itself, from 2026-07-28 on */
export const versionIn = (m: Request) => (m.params?._meta as Record<string, unknown> | undefined)?.[VERSION_KEY] as string | undefined

/** The answer to one message, or nothing if it was only a notice */
export async function answer(message: unknown, all: Ability[], version: string): Promise<Reply | undefined> {
  const m = (message && typeof message === 'object' ? message : {}) as Request, { id, method } = m
  if (typeof method !== 'string') return 'result' in m || 'error' in m ? undefined : refuse(id, -32600, 'This is not a request.')
  if (id === undefined) return undefined
  const said = versionIn(m), isNew = said !== undefined, server = { name: 'human-body', title: 'Human body', version }
  if (isNew && !NEW.includes(said)) return refuse(id, -32022, 'Unsupported protocol version', { supported: [...NEW, ...OLD], requested: said })
  /** `lasting`: it stays the same for as long as this program runs */
  const good = (result: object, lasting = false): Reply => ({
    jsonrpc: '2.0', id: id as Id,
    result: isNew ? { resultType: 'complete', ...result, ...(lasting && { ttlMs: 3_600_000, cacheScope: 'public' }), _meta: { [INFO_KEY]: server } } : result,
  })
  const params = m.params ?? {}, able = { capabilities: { tools: {} }, instructions: ABOUT }
  switch (method) {
    case 'initialize': return { jsonrpc: '2.0', id: id as Id, result: { protocolVersion: OLD.includes(params.protocolVersion as string) ? params.protocolVersion : OLD[0], ...able, serverInfo: server } }
    case 'server/discover': return good({ supportedVersions: [...NEW, ...OLD], ...able }, true)
    case 'ping': return good({})
    case 'tools/list': return good({ tools: all.map(({ name, title, description, inputSchema }) => ({ name, title, description, inputSchema, annotations: { title, readOnlyHint: name !== 'show_report', destructiveHint: false, idempotentHint: true, openWorldHint: false } })) }, true)
    case 'tools/call': {
      const got = await call(all, String(params.name), params.arguments)
      return got ? good({ content: [{ type: 'text', text: got.text }], isError: !got.ok }) : refuse(id, -32602, `There is no tool "${String(params.name)}". There are: ${all.map((a) => a.name).join(', ')}.`)
    }
    default: return refuse(id, -32601, `Method not found: ${method}`)
  }
}
