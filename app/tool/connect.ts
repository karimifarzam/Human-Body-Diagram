// The two ways in for other agents: over a pipe, for programs that start this one themselves, and under an
// address on this computer, for all others.
import { randomBytes, timingSafeEqual } from 'node:crypto'
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import { createInterface } from 'node:readline'
import { ABOUT, call, functions, type Ability } from './abilities.ts'
import { answer, known, refuse, versionIn, type Reply } from './protocol.ts'

/** One message per line. Ends when the other side closes the pipe. */
export async function overPipe(all: Ability[], version: string) {
  const say = (r: Reply | Reply[] | undefined) => void (r && process.stdout.write(JSON.stringify(r) + '\n'))
  const going = new Set<Promise<void>>()
  for await (const line of createInterface({ input: process.stdin, crlfDelay: Infinity })) {
    if (!line.trim()) continue
    const job = respond(line, all, version).then(say)
    going.add(job)
    void job.finally(() => going.delete(job))
  }
  await Promise.all(going)
}

/** `undefined`: nothing to say, because these were only notices */
async function respond(text: string, all: Ability[], version: string): Promise<Reply | Reply[] | undefined> {
  let m: unknown
  try {
    m = JSON.parse(text.replace(/^\uFEFF/, ''))
  } catch {
    return refuse(null, -32700, 'This is not valid JSON.')
  }
  if (!Array.isArray(m)) return answer(m, all, version)
  // Several at once, as revision 2025-03-26 had it
  if (!m.length || m.length > 50) return refuse(null, -32600, 'Give between 1 and 50 requests.')
  const got = (await Promise.all(m.map((x) => answer(x, all, version)))).filter((x) => x !== undefined)
  return got.length ? got : undefined
}

export interface Serving { host: string; port: number; token?: string; origins: string[] }

const LOCAL = /^(localhost|127(\.\d+){3}|\[?::1\]?)$/
export const isLocal = (host: string) => LOCAL.test(host)
export const newToken = () => randomBytes(18).toString('base64url')

const MOST = 1_000_000
async function bodyOf(req: IncomingMessage): Promise<string | undefined> {
  const parts: Buffer[] = []
  let size = 0
  for await (const p of req) {
    if ((size += p.length) > MOST) return undefined
    parts.push(p)
  }
  return Buffer.concat(parts).toString('utf8')
}

const hostOf = (address: string) => {
  try {
    return new URL(address).hostname
  } catch {
    return ''
  }
}

/** The tools, described for programs that read OpenAPI, such as Open WebUI */
const openapi = (all: Ability[], version: string, locked: boolean) => ({
  openapi: '3.1.0',
  info: { title: 'Human body', version, description: ABOUT },
  ...(locked && { security: [{ token: [] }], components: { securitySchemes: { token: { type: 'http', scheme: 'bearer' } } } }),
  paths: Object.fromEntries(all.map((a) => [`/tools/${a.name}`, {
    post: {
      operationId: a.name, summary: a.title, description: a.description,
      requestBody: { required: true, content: { 'application/json': { schema: a.inputSchema } } },
      responses: { 200: { description: 'The answer in words', content: { 'application/json': { schema: { type: 'object', properties: { ok: { type: 'boolean' }, text: { type: 'string' } }, required: ['ok', 'text'] } } } } },
    },
  }])),
})

/** Web pages can reach addresses on this computer too, so whoever asks must be local, invited, or have the token */
export function serve(all: Ability[], version: string, { host, port, token, origins }: Serving) {
  const invited = (origin: string) => LOCAL.test(hostOf(origin)) || origins.includes(origin.replace(/\/$/, ''))
  const allowed = (req: IncomingMessage): number => {
    const { origin, authorization = '' } = req.headers, name = hostOf(`http://${req.headers.host}`)
    // A name that some website made point here
    if (isLocal(host) && !LOCAL.test(name) && name !== 'host.docker.internal') return 403
    if (origin && !invited(origin)) return 403
    if (!token) return 0
    const given = Buffer.from(authorization.replace(/^bearer /i, '')), right = Buffer.from(token)
    return given.length === right.length && timingSafeEqual(given, right) ? 0 : 401
  }
  const server = createServer((req, res) => void handle(req, res).catch(() => (res.headersSent ? res.destroy() : send(res, 500, refuse(null, -32603, 'Something went wrong here.')))))
  const send = (res: ServerResponse, status: number, what?: object, head: Record<string, string> = {}) => {
    res.writeHead(status, { ...(what && { 'content-type': 'application/json' }), 'cache-control': 'no-store', ...head })
    res.end(what && JSON.stringify(what))
  }
  const handle = async (req: IncomingMessage, res: ServerResponse) => {
    const { origin } = req.headers, path = (req.url ?? '/').replace(/[?#].*$/, '').replace(/(.)\/$/, '$1')
    if (origin && invited(origin)) for (const [k, v] of Object.entries({ 'access-control-allow-origin': origin, vary: 'origin' })) res.setHeader(k, v)
    if (req.method === 'OPTIONS' && origin && invited(origin)) return send(res, 204, undefined, { 'access-control-allow-methods': 'GET, POST', 'access-control-allow-headers': String(req.headers['access-control-request-headers'] ?? '*'), 'access-control-max-age': '600' })
    const no = allowed(req)
    if (no) return send(res, no, refuse(null, -32600, no === 401 ? 'The token is missing or wrong. Send it as "Authorization: Bearer …".' : 'Not allowed from there.'), no === 401 ? { 'www-authenticate': 'Bearer' } : {})
    if (path === '/mcp') return req.method === 'POST' ? protocol(req, res) : send(res, 405, refuse(null, -32600, 'Send requests here with POST.'), { allow: 'POST' })
    if (req.method === 'GET' && path === '/openapi.json') return send(res, 200, openapi(all, version, !!token))
    if (req.method === 'GET' && path === '/tools') return send(res, 200, functions(all))
    if (req.method === 'GET' && path === '/') return send(res, 200, { name: 'human-body', version, mcp: '/mcp', openapi: '/openapi.json', functions: '/tools', call: 'POST /tools/<name>' })
    const name = /^\/tools\/(\w+)$/.exec(path)?.[1]
    if (name && req.method === 'POST') {
      const text = await bodyOf(req)
      if (text === undefined) return send(res, 413, { ok: false, text: 'That is too long.' })
      const got = await call(all, name, text)
      // An answer that says what to correct is still an answer: programs hide the text of anything but a 200
      return send(res, got ? 200 : 404, got ?? { ok: false, text: `There is no tool "${name}".` })
    }
    send(res, 404, { ok: false, text: 'There is nothing here. Look at / for what there is.' })
  }
  const protocol = async (req: IncomingMessage, res: ServerResponse) => {
    const text = await bodyOf(req), head = (k: string) => req.headers[k] as string | undefined
    if (text === undefined) return send(res, 413, refuse(null, -32600, 'That is too long.'))
    let m: { id?: unknown; method?: unknown; params?: Record<string, unknown> } | undefined
    try {
      m = JSON.parse(text)
    } catch { /* told by `respond` */ }
    const said = m && !Array.isArray(m) ? versionIn(m) : undefined, version_ = head('mcp-protocol-version')
    if (said !== undefined) {
      // What the headers say must be what the request says
      const wrong = [['mcp-protocol-version', said], ['mcp-method', m!.method], ...(m!.method === 'tools/call' ? [['mcp-name', m!.params?.name]] : [])].find(([k, v]) => plainly(head(k as string)) !== v)
      if (wrong) return send(res, 400, refuse(m!.id, -32020, `Header mismatch: ${wrong[0]} is ${head(wrong[0] as string) === undefined ? 'missing' : `"${head(wrong[0] as string)}"`}, and the request says "${wrong[1]}"`))
    } else if (version_ && !known(version_)) return send(res, 400, refuse(m?.id, -32600, `Unsupported protocol version: ${version_}`))
    const got = await respond(text, all, version)
    if (!got) return send(res, 202)
    const code = Array.isArray(got) ? 0 : got.error?.code ?? 0
    send(res, code === -32700 || code === -32600 || code === -32022 ? 400 : code === -32601 && said !== undefined ? 404 : 200, got)
  }
  return new Promise<{ port: number; close(): void }>((done, fail) => {
    server.once('error', (e: NodeJS.ErrnoException) => fail(new Error(e.code === 'EADDRINUSE' ? `Port ${port} is taken. Choose another with --port.` : e.message)))
    server.listen(port, host.replace(/^\[|\]$/g, ''), () => done({ port: (server.address() as { port: number }).port, close: () => server.close() }))
  })
}

/** A header as it was meant: what does not fit into one is packed as =?base64?…?= */
const plainly = (v: string | undefined) => {
  const packed = v && /^=\?base64\?(.*)\?=$/.exec(v)
  return packed ? Buffer.from(packed[1], 'base64').toString('utf8') : v
}
