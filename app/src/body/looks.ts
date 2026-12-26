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

const EYE = 15, GRISTLE = 16, CLEAR = 19
/** Coverings of the whole body, from outside in */
export const WRAPS: System[] = ['skin', 'fat', 'fascia']
/** Sheets and bands beside the muscles: as clear shells they are only a film over the parts that matter */
const FILM = /aponeurosis|retinaculum|ligament/i
/** The apron of fat over the bowel, which is folded away once something is picked */
const APRON = 'Greater omentum'
/** The film around both lungs, drawn only when it is the thing to look at */
const LINING = 'Pleura'

/** Kind used for display: the visible eye belongs with the skin and muscles as well as with the brain,
 *  and the spleen and thymus with the organs as well as with the lymph. The cartilage of the ear and what lets the
 *  skin glide show as soon as the skin is off, and pads of fat between deeper structures are no part of the layer
 *  under the skin. */
export function kindOf(atlas: Atlas, i: number): string {
  const s = atlas.system[i]
  const { m, n, g } = atlas.raw(i)
  if (s === 'lymph' && /^Spleen$|lobe of thymus$/.test(n)) return 'spleen'
  if (s === 'fat' && atlas.man.groups[g][0] === 'Deep fat') return 'pad'
  if (s === 'deep' && (m === GRISTLE || /^Subcutaneous .*bursa/.test(n))) return 'shallow'
  return m === EYE ? 'eye' : m === CLEAR ? 'clear' : s
}

/** What lies right under the skin without being fat itself */
export const inFat = (atlas: Atlas, i: number) => atlas.raw(i).t === 1 || kindOf(atlas, i) === 'shallow'

/** Is the sheet of fascia what covers the body? Under fat alone it is, too. */
export const sheeted = (shown: System[]) => shown.includes('fascia') || (shown.includes('fat') && shown.every((k) => WRAPS.includes(k)))

export function compose(atlas: Atlas, s: Scene, out: Float32Array): Float32Array {
  const solid = new Set<string>(), ghost = new Set<string>()
  // Over anything that lies deeper, skin, fat and fascia turn to glass
  const deepest = Math.max(...s.shown.map((k) => WRAPS.indexOf(k)).map((i) => (i < 0 ? WRAPS.length : i)))
  for (const k of s.shown) {
    const wrap = WRAPS.indexOf(k)
    if (wrap >= 0 && wrap < deepest) {
      ghost.add(k)
      // What runs in the glass, and the pads of fat below it, stay
      if (k === 'fat') ['strand', 'pad'].forEach((x) => solid.add(x))
      continue
    }
    systemInfo(k).solid.forEach((x) => solid.add(x))
    systemInfo(k).ghost.forEach((x) => ghost.add(x))
  }
  if (s.deep && solid.has('muscle')) ['deep', 'pad'].forEach((x) => solid.add(x))
  const focus = new Set(s.focus), cast = new Set(s.cast), patches = new Set(s.patches), firm = new Set(s.firm)
  const picked = focus.size + cast.size > 0
  // Capsules and ligaments stay solid, except where they hide some of the muscle in hand
  const veil = new Set(s.focus.flatMap((i) => (atlas.raw(i).j ?? []).map((k) => (atlas.source[i] === i ? k : atlas.man.parts[k].x ?? k))))
  // Fat turns to glass around a gland that is picked along with it
  const flesh = new Set(atlas.flesh(s.focus))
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
      out[at + (flesh.has(i) ? 0 : 1)] = 1
      out[at + 2] = 1
      continue
    }
    if (cast.has(i)) {
      out[at] = 1
      continue
    }
    if (!sys || atlas.raw(i).n === 'Motor branch' || atlas.raw(i).n === LINING || (picked && atlas.raw(i).n === APRON)) continue
    const muscle = sys === 'muscle' || sys === 'deep'
    let on = solid.has(sys) || (solid.has('strand') && atlas.raw(i).t === 1)
    if (muscle && (atlas.layer[i] < s.peel || atlas.layers - 1 - atlas.layer[i] >= s.reveal)) on = false
    if (!on) {
      if (bones && sys === 'bone') {
        out[at] = 1
        out[at + 3] = 0.28
      } else if (ghost.has(sys)) out[at + 1] = 1
      continue
    }
    if (!picked || s.around === 'solid' || (firm.has(sys) && !veil.has(i))) {
      out[at] = 1
      out[at + 3] = picked ? 0.28 : 0
    } else if (s.around === 'clear' && !(sys === 'muscle' && FILM.test(atlas.raw(i).n))) out[at + 1] = 1
  }
  return out
}
