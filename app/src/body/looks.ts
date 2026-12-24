// Turns the current choices into how every structure is drawn: solid, as a clear shell, lit up, or receding.
import type { Around } from '../store.ts'
import type { Atlas } from './atlas.ts'
import { systemInfo, type System } from './systems.ts'

export interface Scene {
  shown: System[]
  peel: number
  /** the sheets between muscles, bursae and tendon sheaths too */
  deep: boolean
  /** structures being looked at */
  focus: number[]
  /** other structures that stay solid beside the focus, such as the rest of a working group */
  cast: number[]
  around: Around
  /** muscle layers that have arrived during the opening, counted from the deepest */
  reveal: number
  /** systems that stay solid whatever the focus */
  firm: string[]
  /** origin and insertion areas to paint on the bones */
  patches: number[]
}

const EYE = 15, CLEAR = 19
/** Coverings of the whole body, from outside in */
const WRAPS: System[] = ['skin', 'fascia']
/** Sheets and bands beside the muscles: as clear shells they are only a film over the parts that matter */
const FILM = /aponeurosis|retinaculum|ligament/i

/** Kind used for display: the visible eye belongs with the skin and muscles as well as with the brain,
 *  and the spleen and thymus with the organs as well as with the lymph */
export function kindOf(atlas: Atlas, i: number): string {
  const s = atlas.system[i]
  const m = atlas.raw(i).m
  if (s === 'lymph' && /^Spleen$|lobe of thymus$/.test(atlas.raw(i).n)) return 'spleen'
  return m === EYE ? 'eye' : m === CLEAR ? 'clear' : s
}

export function compose(atlas: Atlas, s: Scene, out: Float32Array): Float32Array {
  const solid = new Set<string>(), ghost = new Set<string>()
  // Over anything that lies deeper, skin and fascia turn to glass
  const deepest = Math.max(...s.shown.map((k) => WRAPS.indexOf(k)).map((i) => (i < 0 ? WRAPS.length : i)))
  for (const k of s.shown) {
    const wrap = WRAPS.indexOf(k)
    if (wrap >= 0 && wrap < deepest) {
      ghost.add(k)
      continue
    }
    systemInfo(k).solid.forEach((x) => solid.add(x))
    systemInfo(k).ghost.forEach((x) => ghost.add(x))
  }
  if (s.deep && solid.has('muscle')) solid.add('deep')
  const focus = new Set(s.focus), cast = new Set(s.cast), patches = new Set(s.patches), firm = new Set(s.firm)
  const picked = focus.size + cast.size > 0
  // A joint in hand is seen between its bones, not in thin air
  const bones = picked && s.around === 'solid' && s.shown.every((k) => k === 'joint')
  out.fill(0)
  for (let i = 0; i < atlas.man.count; i++) {
    const sys = kindOf(atlas, i)
    const at = i * 4
    if (sys === 'patch') {
      if (patches.has(i)) out[at] = 1
      continue
    }
    if (focus.has(i)) {
      out[at] = 1
      out[at + 2] = 1
      continue
    }
    if (cast.has(i)) {
      out[at] = 1
      continue
    }
    if (atlas.raw(i).n === 'Motor branch') continue
    const muscle = sys === 'muscle' || sys === 'deep'
    let on = solid.has(sys)
    if (muscle && (atlas.layer[i] < s.peel || atlas.layers - 1 - atlas.layer[i] >= s.reveal)) on = false
    if (!on) {
      if (bones && sys === 'bone') {
        out[at] = 1
        out[at + 3] = 0.28
      } else if (ghost.has(sys)) out[at + 1] = 1
      continue
    }
    if (!picked || s.around === 'solid' || firm.has(sys)) {
      out[at] = 1
      out[at + 3] = picked ? 0.28 : 0
    } else if (s.around === 'clear' && !(sys === 'muscle' && FILM.test(atlas.raw(i).n))) out[at + 1] = 1
  }
  return out
}
