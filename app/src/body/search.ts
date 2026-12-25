// Finds structures and movements by any name people use for them.
import type { Atlas, Entity, Sex } from './atlas.ts'
import { MOVEMENTS, type Movement } from '../move/library.ts'

/** `only`: which body to turn to for it, if the one on show does not have it */
export type Hit = { type: 'entity'; entity: Entity; why?: string; only?: Sex } | { type: 'movement'; movement: Movement }

interface Row {
  hit: Hit
  title: string
  names: { text: string; shown?: string; weight: number; exact?: boolean }[]
  /** nudges well-known structures ahead of small ones with similar names */
  lift: number
}

const plain = (s: string) => s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9 ]+/g, ' ').replace(/\s+/g, ' ').trim()

const LIFT: Partial<Record<Entity['kind'], number>> = { Muscle: 0.12, Bone: 0.1, Organ: 0.09, Heart: 0.09, Nerve: 0.06, Artery: 0.05, Vein: 0.03, Joint: 0.02, Skin: -0.15, Lymph: -0.02 }

export class Search {
  private rows: Row[]

  /** `famous` holds names people look for most; they win over obscure ones that match equally well.
   *  `other` is the body that is not on show: what only that one has is found as well */
  constructor(atlas: Atlas, famous: ReadonlySet<string> = new Set(), other?: Atlas) {
    const list = [...atlas.entities.map((e): Hit & { type: 'entity' } => ({ type: 'entity', entity: e })), ...(other?.entities ?? []).filter((e) => !atlas.bySlug.has(e.slug)).map((e): Hit & { type: 'entity' } => ({ type: 'entity', entity: e, only: other!.sex }))]
    this.rows = list.map((hit) => ({ hit, e: hit.entity })).map(({ hit, e }) => ({
      hit,
      title: e.title,
      names: [{ text: plain(e.title), weight: 1 }, ...e.also.map((a) => ({ text: plain(a), shown: a, weight: 0.94 }))],
      lift: (LIFT[e.kind] ?? 0) + Math.min(0.1, e.size * 0.25) - (e.group ? 0.04 : 0) - (e.variable ? 0.08 : 0) + (famous.has(e.title) ? 0.1 : 0),
    }))
    for (const m of MOVEMENTS) this.rows.push({ hit: { type: 'movement', movement: m }, title: m.name, names: [{ text: plain(m.name), weight: 0.98 }, { text: plain(m.also ?? ''), shown: m.also, weight: 0.9 }].filter((n) => n.text), lift: 0.08 })
  }

  /** Latin names arrive later, with the descriptions */
  latin(names: (e: Entity) => string | undefined) {
    for (const r of this.rows) {
      if (r.hit.type !== 'entity') continue
      const la = names(r.hit.entity)
      if (la) r.names.push({ text: plain(la), shown: la, weight: 0.8, exact: true })
    }
  }

  find(query: string, limit = 40): Hit[] {
    const q = plain(query)
    if (!q) return []
    const words = q.split(' ')
    const out: { r: Row; s: number; why?: string }[] = []
    for (const r of this.rows) {
      let best = 0
      let why: string | undefined
      for (const n of r.names) {
        const s = score(n.text, q, words, n.exact) * n.weight
        if (s > best) {
          best = s
          why = n.shown
        }
      }
      if (best > 0) out.push({ r, s: best + r.lift, why })
    }
    out.sort((a, b) => b.s - a.s || a.r.title.length - b.r.title.length)
    return out.slice(0, limit).map(({ r, why }) => (r.hit.type === 'entity' ? { ...r.hit, why } : r.hit))
  }
}

function score(text: string, q: string, words: string[], exact = false): number {
  if (text === q) return 2
  if (text.startsWith(q)) return 1.6 - Math.min(0.25, (text.length - q.length) * 0.008)
  const at = text.split(' ')
  // Every word typed must begin a word of the name, in any order
  let hit = 0
  for (const w of words) if (at.some((t) => t.startsWith(w))) hit++
  if (hit === words.length) return 1.25 - Math.min(0.3, (at.length - words.length) * 0.05)
  if (text.includes(q)) return 0.8
  if (exact) return 0
  // One slip of the finger is forgiven in longer words
  const near = words.every((w) => at.some((t) => t.startsWith(w) || (w.length > 4 && slip(w, t.slice(0, w.length + 1)))))
  return near ? 0.7 : 0
}

/** Whether two words differ by at most one letter (two in long words) */
function slip(a: string, b: string): boolean {
  const limit = a.length > 7 ? 2 : 1
  let row = Array.from({ length: b.length + 1 }, (_, i) => i)
  for (let i = 1; i <= a.length; i++) {
    const next = [i]
    for (let j = 1; j <= b.length; j++) next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1))
    row = next
  }
  return Math.min(...row.slice(-3)) <= limit
}
