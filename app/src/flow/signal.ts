// One command from the brain to a muscle: where it runs, and how long each stretch takes.
import type { Atlas, Entity, Side } from '../body/atlas.ts'
import type { Stage } from '../body/stage.ts'

export interface Leg {
  title: string
  /** structure to look up, if it has its own entry */
  entity: Entity | null
  /** metres from the start */
  from: number
  to: number
  /** milliseconds from the start */
  t0: number
  t1: number
  /** metres per second; 0 where the signal waits to be handed over */
  speed: number
  say: string
}

/** Time from the electrical signal reaching a muscle to a pull that can be felt */
export const PULL = 30
const HANDOVER = 1
const SPLIT = 0.66

export class Signal {
  readonly legs: Leg[] = []
  readonly metres: number
  readonly ms: number
  readonly parts: number[]
  readonly points: Float32Array
  /** side of the brain the command starts on */
  readonly brainSide: Side

  constructor(stage: Stage, muscle: Entity, side: Side) {
    const { atlas, body } = stage
    const [key, ...segments] = muscle.muscle?.r ?? ['']
    const route = atlas.content.routes[key]
    const first = muscle.muscle?.p[0] ?? muscle.left[0]
    const goal = side === 'r' && atlas.twin[first] >= 0 ? atlas.twin[first] : first
    this.brainSide = side === 'l' ? 'r' : 'l'
    this.points = route ? body.signal(Uint32Array.from(route.p), route.last, Uint32Array.from(segments), goal, route.tract) : new Float32Array(0)
    this.parts = [...body.lit()]
    const n = this.points.length / 5
    this.metres = n ? this.points[(n - 1) * 5 + 3] : 0

    // Runs of points in the same structure
    const runs: { part: number; from: number; to: number }[] = []
    for (let i = 0; i < n; i++) {
      const part = this.points[i * 5 + 4], d = this.points[i * 5 + 3]
      const last = runs[runs.length - 1]
      if (last && last.part === part) last.to = d
      else {
        if (last) last.to = d
        runs.push({ part, from: d, to: d })
      }
    }
    const nerve = route?.tract === 0 ? 48 : route?.tract === 2 ? 55 : 58
    let t = 0
    const add = (title: string, entity: Entity | null, from: number, to: number, speed: number, ms: number, say = '') => {
      this.legs.push({ title, entity, from, to, t0: t, t1: t + ms, speed, say })
      t += ms
    }
    const cranial = !segments.length
    // The brachial plexus is one stretch to the reader, however many named pieces it is made of
    const plexus = /brachial plexus/
    const web = runs.filter((r) => plexus.test(atlas.raw(r.part).n))
    for (const [i, r] of runs.entries()) {
      const name = atlas.raw(r.part).n
      if (web.includes(r)) {
        if (r !== web[0]) continue
        const end = web[web.length - 1].to
        const via = web.slice(1).map((x) => atlas.raw(x.part).n.replace(/ of (\w+ trunk of )?brachial plexus/, '').toLowerCase())
        add('Brachial plexus', atlas.named('Brachial plexus') ?? own_(atlas, r.part), r.from, end, nerve, ((end - r.from) / nerve) * 1000, `Fibres from ${segmentName(segments)} regroup here on their way to the arm${via.length ? `, through the ${list([...new Set(via)])}` : ''}.`)
        continue
      }
      const own = atlas.of(r.part) ?? null
      const ms = (v: number) => ((r.to - r.from) / v) * 1000
      if (name === 'Corticospinal tract') {
        add(cranial ? 'Motor cortex to brainstem' : 'Motor cortex to spinal cord', atlas.named('Precentral gyrus') ?? null, r.from, r.to, 65, ms(65), 'Starts in the strip of cortex that maps this part of the body, and crosses to the other side in the brainstem.')
        add(cranial ? 'Handover in the brainstem' : `Handover at ${segmentName(segments)}`, null, r.to, r.to, 0, HANDOVER, 'The first nerve cell passes the command to a second one, which reaches all the way to the muscle.')
      } else if (name === 'Motor branch') add('Branch into the muscle', null, r.from, r.to, nerve * 0.85, ms(nerve * 0.85))
      else if (r.to - r.from > 0.004 || i === runs.length - 1) add(own?.title ?? name, own, r.from, r.to, nerve, ms(nerve))
      else if (this.legs.length) this.legs[this.legs.length - 1].to = r.to
    }
    if (n) {
      add('Nerve meets muscle', null, this.metres, this.metres, 0, HANDOVER, 'A chemical messenger, acetylcholine, crosses a gap thirty nanometres wide.')
      add(`${muscle.title} pulls`, muscle, this.metres, this.metres, 0, PULL, 'Calcium floods the fibres. The first tug comes after about 12 milliseconds and builds from there.')
    }
    this.ms = t
  }

  /** How far the signal has come after some milliseconds */
  at(ms: number): number {
    const l = this.legAt(ms)
    if (!l) return ms <= 0 ? 0 : this.metres
    return l.t1 > l.t0 ? l.from + ((l.to - l.from) * (ms - l.t0)) / (l.t1 - l.t0) : l.to
  }

  legAt(ms: number): Leg | undefined {
    return this.legs.find((l) => ms >= l.t0 && ms < l.t1)
  }

  /**
   * Place on a timeline that gives the journey and the pull that follows a fair share each.
   * The journey is the shorter of the two but has more to show.
   */
  share(ms: number): number {
    const a = this.arrival
    return ms < a ? (SPLIT * ms) / a : Math.min(1, SPLIT + ((1 - SPLIT) * (ms - a)) / PULL)
  }
  /** The other way round */
  msAt(share: number): number {
    const a = this.arrival
    return share < SPLIT ? (share / SPLIT) * a : a + ((share - SPLIT) / (1 - SPLIT)) * PULL
  }

  /** Milliseconds until the muscle receives the command */
  get arrival(): number {
    return this.ms - PULL
  }
}

const own_ = (atlas: Atlas, part: number) => atlas.of(part) ?? null
const list = (w: string[]) => (w.length < 2 ? w.join('') : `${w.slice(0, -1).join(', ')} and ${w[w.length - 1]}`)

/** Cord segment names: C1 is 0 */
export function segmentName(s: number[]): string {
  const one = (i: number) => (i < 8 ? `C${i + 1}` : i < 20 ? `T${i - 7}` : i < 25 ? `L${i - 19}` : `S${i - 24}`)
  if (!s.length) return ''
  return s.length === 1 ? one(s[0]) : `${one(s[0])} to ${one(s[s.length - 1])}`
}

export const hasSignal = (atlas: Atlas, e: Entity) => !!e.muscle?.r && !!atlas.content.routes[e.muscle.r[0]]
