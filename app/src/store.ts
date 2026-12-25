// What the person has chosen. Everything on screen follows from this.
import { useSyncExternalStore } from 'react'
import type { Sex, Side } from './body/atlas.ts'
import type { System } from './body/systems.ts'
import type { Report } from './case/scene.ts'
import type { Load } from './move/run.ts'
import { early } from './start.ts'

export type Mode = 'explore' | 'move' | 'blood' | 'signals'
export type Around = 'solid' | 'clear' | 'hidden'
export type Theme = 'dark' | 'light'

export interface State {
  /** 0 before the renderer runs, 1 while the first picture is on its way, then 2. early.ts draws the bar. */
  loaded: 0 | 1 | 2
  failed: string | null
  /** goes up each time a lost picture has been drawn again */
  round: number
  /** the body on show; the one the person chose last, kept for the next visit; and whether hers is still on its way */
  body: Sex
  own: Sex
  coming: boolean
  /** she was asked for and did not arrive */
  missed: boolean
  mode: Mode
  shown: System[]
  /** taps in the line-up add a system instead of switching to it */
  combine: boolean
  /** muscle layers taken off */
  peel: number
  /** sheets between the muscles, bursae and tendon sheaths are drawn as well */
  deep: boolean
  /** index of the selected structure */
  selected: number | null
  side: Side
  around: Around
  /** contraction of the selected muscle, or null while the body rests */
  contract: number | null
  /** which way of the selected joint is under the slider, and how far it has been taken in degrees; null at rest */
  way: number
  turn: number | null
  /** the contraction or joint control is playing by itself */
  pumping: boolean
  hover: number | null
  movement: string | null
  playing: boolean
  speed: number
  load: Load
  /** muscle singled out in the score */
  solo: number | null
  bpm: number
  /** the heart is held at one moment of its beat */
  held: boolean
  slow: boolean
  /** vessel followed from the heart */
  vessel: number | null
  /** muscle at the end of the followed signal */
  target: number | null
  /** a medical report shown on the body, whether as things stand before or after, and the finding in hand */
  report: Report | null
  after: boolean
  finding: number | null
  /** the explanation of how to bring a report here is open */
  asking: boolean
  labels: boolean
  theme: Theme
  quality: 'auto' | 'fine' | 'light'
  search: boolean
  /** descriptions and Latin names have arrived */
  texts: boolean
}

const saved = (): Partial<State> => {
  try {
    const s = JSON.parse(localStorage.getItem('human-body') ?? '{}')
    return { own: s.body === 'female' ? 'female' : 'male', theme: s.theme === 'light' ? 'light' : 'dark', labels: s.labels !== false, quality: ['fine', 'light'].includes(s.quality) ? s.quality : 'auto' }
  } catch {
    return {}
  }
}

let state: State = {
  loaded: 0, failed: null, round: 0, body: early.body, own: 'male', coming: false, missed: false, mode: 'explore', shown: ['muscle'], combine: false, peel: 0, deep: false, selected: null, side: 'l', around: 'solid',
  contract: null, way: 0, turn: null, pumping: false, hover: null, movement: null, playing: true, speed: 1, load: 'light', solo: null, bpm: 68, held: false, slow: false, vessel: null,
  target: null, report: null, after: false, finding: null, asking: false, labels: true, theme: 'dark', quality: 'auto', search: false, texts: false, ...saved(),
}

/** No muscle or joint is being worked by hand */
export const STILL = { contract: null, way: 0, turn: null, pumping: false } satisfies Partial<State>

/** Nothing chosen yet */
export const BLANK: State = state

type Listener = (now: State, before: State) => void
const listeners = new Set<Listener>()

export const get = () => state

export function set(patch: Partial<State>) {
  const before = state
  for (const k in patch) if (!Object.is(patch[k as keyof State], state[k as keyof State])) {
    state = { ...state, ...patch }
    break
  }
  if (state === before) return
  if (state.own !== before.own || state.theme !== before.theme || state.labels !== before.labels || state.quality !== before.quality) {
    try {
      localStorage.setItem('human-body', JSON.stringify({ body: state.own, theme: state.theme, labels: state.labels, quality: state.quality }))
    } catch { /* private browsing */ }
  }
  for (const l of [...listeners]) l(state, before)
}

export function watch(l: Listener) {
  listeners.add(l)
  return () => void listeners.delete(l)
}

export function use<T>(pick: (s: State) => T): T {
  return useSyncExternalStore(watch, () => pick(state))
}
