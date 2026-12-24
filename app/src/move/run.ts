// What a movement asks of the body at each moment: joint angles and the effort of every muscle.
import type { Bursts, Movement } from './library.ts'
import { angle, between, place, walk, type Pose } from './pose.ts'

export type Side = 'l' | 'r'
export type Load = 'none' | 'light' | 'heavy'

/** One muscle, on one side of the body, taking part in a movement */
export interface Part {
  unit: string
  side: Side
  /** Share of its maximum at the hardest point of a heavy repetition */
  weight: number
  /** `work` drives or steadies the movement; `yield` lets go and is stretched */
  role: 'work' | 'yield'
  bursts?: Bursts
}

export const other = (s: Side): Side => (s === 'l' ? 'r' : 'l')

/** Whether changing the resistance makes sense */
export const loadable = (m: Movement) => !m.timing && /\b(weight|band|bar|cable|screw|handle|towel)\b/.test(m.against) && !/weight of|air/.test(m.against)

// Share of the full effort needed with no added load: lifting your own body takes more than a hand
const own = (m: Movement) => (/body weight/.test(m.against) ? 0.5 : 0.24)

const strain = (m: Movement, load: Load) => {
  if (m.timing) return 1
  if (!loadable(m)) return 0.62
  const o = own(m)
  return o + (1 - o) * (load === 'none' ? 0 : load === 'light' ? 0.4 : 1)
}

/** Everyone taking part, hardest worker first */
export function cast(m: Movement, side: Side): Part[] {
  const out: Part[] = []
  const add = (w: Record<string, number>, role: Part['role'], sides: Side[]) => {
    for (const unit in w) for (const s of sides) out.push({ unit, side: s, weight: w[unit], role, bursts: m.timing?.[unit] })
  }
  const here: Side[] = m.sides === 'one' ? [side] : ['l', 'r']
  add(m.work, 'work', here)
  if (m.across) add(m.across, 'work', [other(side)])
  add(Object.fromEntries((m.yield ?? []).map((u) => [u, 0.05])), 'yield', here)
  return out.sort((a, b) => b.weight - a.weight)
}

const ease = (x: number) => x * x * x * (x * (x * 6 - 15) + 10)
const LIFT = 0.42, HOLD = 0.54, LOWER = 0.94

export type Stage = 'lift' | 'hold' | 'lower' | 'rest' | 'cycle'

/** How far through its range a movement is at a point in the cycle, and which way it is going */
export function progress(m: Movement, t: number): { k: number; stage: Stage } {
  t -= Math.floor(t)
  if (m.cycle) return { k: t, stage: 'cycle' }
  if (t < LIFT) return { k: ease(t / LIFT), stage: 'lift' }
  if (t < HOLD) return { k: 1, stage: 'hold' }
  if (t < LOWER) return { k: 1 - ease((t - HOLD) / (LOWER - HOLD)), stage: 'lower' }
  return { k: 0, stage: 'rest' }
}

/** Point in the cycle where a movement is a share `k` of the way up */
export function moment(m: Movement, k: number): number {
  if (m.cycle) return k
  let [a, b] = [0, LIFT]
  for (let i = 0; i < 24; i++) {
    const c = (a + b) / 2
    if (ease(c / LIFT) < k) a = c
    else b = c
  }
  return (a + b) / 2
}

const raw = (m: Movement, k: number): Pose => (m.cycle ? m.cycle(k) : between(m.from ?? {}, m.to ?? {}, k))

/** Joint angles, by engine name, at a point in the cycle */
export function pose(m: Movement, t: number, side: Side): Pose {
  return place(raw(m, progress(m, t).k), m.sides, side)
}

const sine = (deg: number) => Math.abs(Math.sin((deg * Math.PI) / 180))

const peaks = new WeakMap<Movement, number>()
function demand(m: Movement, k: number): number {
  if (m.load === 'steady') return 1
  if (m.load === 'range') return 0.3 + 0.7 * k
  const { sine: name, plus = 0 } = m.load
  const at = (k: number) => sine(Math.min(179, Math.max(0, Math.abs(angle(raw(m, k), name)) + plus)))
  let top = peaks.get(m)
  if (top === undefined) {
    top = 0
    for (let i = 0; i <= 24; i++) top = Math.max(top, at(i / 24))
    peaks.set(m, top)
  }
  return 0.12 + 0.88 * (at(k) / (top || 1))
}

const bump = (x: number) => (Math.abs(x) >= 1 ? 0 : Math.cos((x * Math.PI) / 2) ** 2)

/** Effort of one muscle, as a share of its maximum */
export function effort(m: Movement, p: Part, t: number, load: Load): number {
  t -= Math.floor(t)
  if (p.bursts) {
    // Both legs take the same steps, half a stride apart
    const u = m.cycle && p.side === 'r' ? t + 0.5 : t
    let a = 0.02
    for (const [c, w, h] of p.bursts) {
      const d = u - c - Math.round(u - c)
      a = Math.max(a, h * bump(d / w))
    }
    return a
  }
  if (p.role === 'yield') return 0.03
  // Lowering a load takes roughly six tenths of the effort of lifting it, since a muscle is stronger while it lengthens
  const on = Math.min(1, t / 0.07)
  const turn = (a: number, b: number) => Math.min(1, Math.max(0, (t - a) / (b - a)))
  const way = 1 - 0.1 * turn(LIFT - 0.05, LIFT + 0.03) - 0.32 * turn(HOLD - 0.02, HOLD + 0.07)
  const off = 1 - turn(LOWER - 0.07, LOWER + 0.02)
  const a = p.weight * strain(m, load) * demand(m, progress(m, t).k) * way * ease(on) * ease(off)
  return Math.max(0.02, a)
}

export { walk }
