// A case: what a medical report says about one body, as a list of structures and what becomes of each. It
// travels in the part of a link behind the #, which browsers keep to themselves, and is only ever shown as text.

/** What becomes of a structure. Drawn in this order, so that the first wins where two cover the same part. */
export const STATES = ['removed', 'repaired', 'affected', 'risk', 'landmark'] as const
export type Fate = (typeof STATES)[number]
export type Sided = 'left' | 'right' | 'both'

export interface CaseItem {
  part: string
  side?: Sided
  /** where on it: a named place, `origin` or `insertion`, or words such as `upper outer` */
  at?: string
  /** how big the finding is, in centimetres */
  size?: number
  /** what the report calls it, such as `Lump` or `Fracture`; the structure if not given */
  label?: string
  state: Fate
  note?: string
}

export interface Case {
  title: string
  note?: string
  /** an operation ahead, one that is over, or none */
  when: 'planned' | 'done' | 'now'
  body?: 'male' | 'female'
  items: CaseItem[]
}

/** How long a text may be, and how much of anything a link may hold */
export const LIMITS = { title: 120, note: 1200, itemNote: 400, name: 120, label: 48, items: 60, bytes: 200_000 }

/** What stands above each list of them */
export const FATES: Record<Fate, Record<Case['when'], string>> = {
  removed: { planned: 'Will be removed', done: 'Was removed', now: 'Missing' },
  repaired: { planned: 'Will be repaired or replaced', done: 'Was repaired or replaced', now: 'Repaired or replaced' },
  affected: { planned: 'Affected', done: 'Affected', now: 'Affected' },
  risk: { planned: 'Close by', done: 'Close by', now: 'Close by' },
  landmark: { planned: 'Stays', done: 'Still there', now: 'For orientation' },
}

const WORDS: Record<Fate, RegExp> = {
  removed: /^(removed?|removal|resect\w*|excis\w*|cut out|taken( out)?|dissect\w*|amputat\w*|extract\w*|gone|absent|missing)$/,
  repaired: /^(repair\w*|replac\w*|reconstruct\w*|fus(ed|ion)|fixed|fixation|implant\w*|stent\w*|bypass\w*|graft\w*|transplant\w*|treated|anastomos\w*)$/,
  affected: /^(affect\w*|diseased?|involved|injur\w*|torn|tear|ruptur\w*|fractur\w*|broken|tumou?r|cancer\w*|lesion|inflam\w*|swollen|narrow\w*|stenos\w*|block\w*|damaged|degenerat\w*|herni\w*|prolaps\w*|abnormal|positive|findings?|biops\w*|strain\w*|sprain\w*|nodul\w*|cysts?|stones?|polyps?|mass|lump|aneurysm\w*|clot\w*|thrombos\w*|metasta\w*|bleed\w*|infect\w*|infarct\w*|ulcer\w*|plaque)$/,
  risk: /^((at )?risk\w*|close( by)?|near(by)?|adjacent|spared?|preserv\w*|protect\w*|watch\w*|threatened|compress\w*)$/,
  landmark: /^(landmarks?|orientation|for orientation|context|reference|normal|healthy|intact|unaffected)$/,
}

const text = (x: unknown, most: number) =>
  (typeof x === 'string' || typeof x === 'number' ? String(x) : '').replace(/[\u0000-\u0008\u000b-\u001f\u007f\u200b-\u200f\u2028-\u202e\u2066-\u2069]/g, ' ').replace(/[^\S\n]+/g, ' ').trim().slice(0, most)

export function fateOf(x: unknown): Fate | undefined {
  const w = text(x, 40).toLowerCase().replace(/[_-]+/g, ' ')
  return STATES.find((s) => WORDS[s].test(w))
}

export function sideOf(x: unknown): Sided | undefined {
  const w = text(x, 20).toLowerCase()
  return /^(l|left|lt|sinister)$/.test(w) ? 'left' : /^(r|right|rt|dexter)$/.test(w) ? 'right' : /^(both|bilateral(ly)?|b|left and right|right and left)$/.test(w) ? 'both' : undefined
}

/** Centimetres from a number, `14 mm`, `2.3 cm` or `2.3 x 1.8 cm`, where the longest counts */
export function sizeOf(x: unknown): number | undefined {
  if (typeof x === 'number') return x > 0 ? Math.min(30, x) : undefined
  const w = text(x, 40).toLowerCase().replace(/,(?=\d)/g, '.')
  const all = [...w.matchAll(/\d+(\.\d+)?/g)].map((m) => Number(m[0]))
  if (!all.length) return undefined
  const unit = /\bmm\b|\dmm/.test(w) ? 0.1 : /\bin(ch|ches)?\b|"/.test(w) ? 2.54 : 1
  return Math.min(30, Math.max(...all) * unit) || undefined
}

/** In whatever words the time is told */
function whenOf(x: unknown): Case['when'] | undefined {
  const w = text(x, 40).toLowerCase()
  return /^(done|past|after|over|performed|completed|finished|last|yesterday|earlier|previous|already|had|was)|\bago\b/.test(w) ? 'done'
    : /^(now|none|no\b|current|today|present)/.test(w) ? 'now'
    : /^(plan|ahead|next|tomorrow|upcoming|soon|future|before|scheduled|will|pre|in )/.test(w) ? 'planned' : undefined
}

const TOP = /^(title|note|when|body|items)$/, FIELD = /^(part|name|structure|state|status|side|at|where|place|size|label|note|away)$/
/** What is there under a name that means nothing here, so that it does not get lost unseen */
const strange = (o: Record<string, unknown>, known: RegExp) => Object.keys(o).filter((k) => !known.test(k) && o[k] !== null && o[k] !== '').map((k) => `"${text(k, 40)}"`)

/** Make a case of whatever was given. What cannot be used is left out and named in `problems`. */
export function clean(x: unknown): { value: Case; problems: string[] } {
  const problems: string[] = []
  const o = (x && typeof x === 'object' ? x : {}) as Record<string, unknown>
  const list = Array.isArray(x) ? x : Array.isArray(o.items) ? o.items : []
  if (!list.length) problems.push('There are no items. A case needs a list called "items".')
  if (list.length > LIMITS.items) problems.push(`Only the first ${LIMITS.items} items are used.`)
  const items = list.slice(0, LIMITS.items).flatMap((y: unknown, i): CaseItem[] => {
    const q = (typeof y === 'string' ? { part: y } : y && typeof y === 'object' ? y : {}) as Record<string, unknown>
    const part = text(q.part ?? q.name ?? q.structure, LIMITS.name)
    if (!part) {
      problems.push(`Item ${i + 1} has no "part".`)
      return []
    }
    const state = fateOf(q.state ?? q.status)
    if (!state) problems.push(q.state === undefined ? `"${part}" has no "state". Use one of: ${STATES.join(', ')}.` : `"${part}": the state "${text(q.state, 40)}" is not known. Use one of: ${STATES.join(', ')}.`)
    const odd = strange(q, FIELD)
    if (odd.length) problems.push(`"${part}": ${odd.join(' and ')} ${odd.length > 1 ? 'are' : 'is'} not known and would be lost. An item has: part, side, at, size, label, state, note.`)
    const side = sideOf(q.side)
    if (q.side !== undefined && q.side !== null && !side) problems.push(`"${part}": the side "${text(q.side, 20)}" is not known. Use left, right or both.`)
    const sizes = Array.isArray(q.size) ? q.size : [q.size], read = sizes[0] === undefined || sizes[0] === null ? undefined : sizeOf(sizes[0]), size = read && Number(read.toFixed(2))
    if (sizes.length > 1) problems.push(`"${part}" has more than one size: ${sizes.map((s) => `"${text(s, 40)}"`).join(' and ')}. Give the one of the finding, and the rest in the note.`)
    if (typeof sizes[0] === 'string' && size && AWAY.test(sizes[0])) problems.push(`"${part}": the size "${text(sizes[0], 40)}" is a distance. Give how big the finding is itself. ${NIPPLE.test(sizes[0]) ? 'A distance from the nipple belongs into "at", such as "10 o\'clock 5 cm from the nipple".' : 'Put the distance in the note.'}`)
    if (q.away) problems.push(`"${part}": "${text(q.away, 60)}" is a distance and not a size. Put it in the note, and say where the finding is in words such as "upper outer".`)
    if (sizes[0] && !size) problems.push(`"${part}": the size "${text(sizes[0], 40)}" could not be read. Write it as "14 mm" or "2.3 cm".`)
    const at = text(q.at ?? q.place ?? q.where, LIMITS.name), note = text(q.note, LIMITS.itemNote), label = text(q.label, LIMITS.label)
    return [{ part, ...(side && { side }), ...(at && { at }), ...(size && { size }), ...(label && { label }), state: state ?? 'affected', ...(note && { note }) }]
  })
  const when = whenOf(o.when), note = text(o.note, LIMITS.note), body = text(o.body, 20).toLowerCase()
  if (text(o.when, 40) && !when) problems.push(`"when" is "${text(o.when, 40)}". Use planned, done or now.`)
  const odd = strange(o, TOP)
  if (odd.length && !Array.isArray(x)) problems.push(`${odd.join(' and ')} ${odd.length > 1 ? 'are' : 'is'} not known and would be lost. A case has: title, note, when, body, items.`)
  const value: Case = {
    title: text(o.title, LIMITS.title) || 'What the report says',
    ...(note && { note }),
    when: when ?? (items.some((q) => q.state === 'removed' || q.state === 'repaired') ? 'planned' : 'now'),
    ...(/^(f|female|woman)$/.test(body) ? { body: 'female' as const } : /^(m|male|man)$/.test(body) ? { body: 'male' as const } : {}),
    items,
  }
  return { value, problems }
}

/** `5 cm from the nipple`, or `5 cm FN`: how reports on the breast say how far out something is */
export const NIPPLE = /(\d+(?:[.,]\d+)?)\s*(mm|cm)\s*(?:from\s+(?:the\s+)?nipple|fn\b)/i

/** Words that make a length a distance, and not the size of something */
const AWAY = /\b(from|above|below|beyond|away|behind|under|beside|past|to|off|into)\b|\bFN\b/i

/** An item on one line: `Lump = left lobe of thyroid gland, 2.3 cm: seen in March`. What stands behind the
 *  commas is a side, a size or a place on the structure. */
export function quick(line: string): Record<string, unknown> {
  const [, label, body = '', note] = /^(?:([^=,:]*)=)?([^:]*)(?::([^]*))?$/.exec(line) ?? []
  const [part, ...more] = body.replace(/(\d),(\d)/g, '$1.$2').split(',').map((s) => s.trim()).filter(Boolean)
  const out: Record<string, unknown> = { part, ...(label?.trim() && { label }), ...(note?.trim() && { note }) }
  const at: string[] = [], sizes: string[] = [], away: string[] = []
  for (const m of more) {
    if (sideOf(m)) out.side = m
    else if (!/^\D{0,8}\d[\d.\s]*([x×]|by|mm|cm|inch)/i.test(m) || NIPPLE.test(m)) at.push(m)
    else (AWAY.test(m) ? away : sizes).push(m)
  }
  if (at.length) out.at = at.join(' ')
  if (sizes.length) out.size = sizes.length > 1 ? sizes : sizes[0]
  if (away.length) out.away = away.join(', ')
  return out
}

const sized = (cm: number) => (cm < 1 ? `${Number((cm * 10).toFixed(1))} mm` : `${Number(cm.toFixed(2))} cm`)
/** The other way round */
const asLine = (i: CaseItem) => `${i.label ? `${i.label}=` : ''}${[i.part, i.side, i.at, i.size && sized(i.size)].filter(Boolean).join(', ')}${i.note ? `: ${i.note}` : ''}`

// ---- In a link ----

/** Compressed, for what does not fit the plain form */
export const MARK = 'case='
/** `case?title=…&removed=left kidney&risk=…`: one item each as `quick` reads them. An assistant or a person can
 *  write it by hand, and a slip in copying it costs a word and not the whole report. */
export const PLAIN = 'case?'

/** The plain text of a link */
export function plain(c: Case): string {
  const hex = (x: string) => `%${x.charCodeAt(0).toString(16).toUpperCase()}`
  const code = (s: string) => encodeURIComponent(s).replace(/[()'*!]/g, hex).replace(/%20/g, '+').replace(/%(2C|3A|2F|3D)/g, (x) => decodeURIComponent(x))
  const all: [string, string | undefined][] = [['title', c.title], ['when', c.when], ['body', c.body], ['note', c.note], ...c.items.map((i): [string, string] => [i.state, asLine(i)])]
  // Programs that find links in a text leave out a mark at the very end
  return PLAIN + all.flatMap(([k, v]) => (v ? [`${k}=${code(v)}`] : [])).join('&').replace(/[.,:;?]$/, hex)
}

function plainCase(query: string): { value: Case; problems: string[] } {
  const o: Record<string, unknown> = {}, items: Record<string, unknown>[] = [], odd: string[] = []
  for (const [k, v] of new URLSearchParams(query)) {
    const key = k.trim().toLowerCase(), state = fateOf(key)
    if (/^(title|note|when|body)$/.test(key)) o[key] = v
    else if (state) items.push({ ...quick(v), state })
    else odd.push(`"${text(k, 40)}" is not known. Use title, note, when or one of: ${STATES.join(', ')}.`)
  }
  const { value, problems } = clean({ ...o, items })
  return { value, problems: [...odd, ...problems] }
}

/** The text of a link from compressed JSON (deflate without a header) */
export function wrap(packed: Uint8Array): string {
  let s = ''
  for (const b of packed) s += String.fromCharCode(b)
  return MARK + btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

export function unwrap(code: string): Uint8Array<ArrayBuffer> {
  const s = atob(code.replace(/-/g, '+').replace(/_/g, '/'))
  return Uint8Array.from(s, (c) => c.charCodeAt(0))
}

async function inflate(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader()
  const parts: Uint8Array[] = []
  let size = 0
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    // Little can be packed to become a lot
    if ((size += value.length) > LIMITS.bytes) throw new Error('too long')
    parts.push(value)
  }
  return new Blob(parts as Uint8Array<ArrayBuffer>[]).text()
}

/** The case in an address, if there is one: a line for every item, compressed JSON, or the JSON itself */
export async function read(hash: string, unpack = inflate): Promise<{ value: Case; problems: string[] } | null> {
  const h = hash.replace(/^#/, '')
  if (h.length > LIMITS.bytes) throw new Error('too long')
  if (h.startsWith(PLAIN)) return plainCase(h.slice(PLAIN.length))
  if (!h.startsWith(MARK)) return null
  const code = h.slice(MARK.length)
  if (/^(\{|\[|%7b|%5b)/i.test(code)) {
    let json = code
    try {
      json = decodeURIComponent(code)
    } catch { /* written without encoding, with a % of its own */ }
    if (json.length > LIMITS.bytes) throw new Error('too long')
    return clean(JSON.parse(json))
  }
  // A mail program may have split the link or added a full stop
  return clean(JSON.parse(await unpack(unwrap(code.replace(/[^A-Za-z0-9_-]/g, '')))))
}
