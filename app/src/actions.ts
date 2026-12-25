// Things a person can do. Controls, search, links and gestures all go through here.
import type { Entity, Side } from './body/atlas.ts'
import { HOME, type System } from './body/systems.ts'
import type { Director } from './director.ts'
import { MOVEMENTS, type Movement } from './move/library.ts'
import type { Role } from './move/roles.ts'
import { sideFor } from './move/roles.ts'
import { get, set, STILL, type Around, type Mode } from './store.ts'

let director: Director | null = null
export const attach = (d: Director | null) => void (director = d)
export const theDirector = () => director

const INNER = /sphenoid|ethmoid|vomer|palatine|concha|septal|sinus|arytenoid|corniculate/i

/** Look at one structure. Links and search fly there; a tap in the scene leaves the camera alone. */
export function select(e: Entity, { side, fly = true, around }: { side?: Side; fly?: boolean; around?: Around } = {}) {
  const d = director
  if (!d) return
  const s = get()
  const { atlas } = d.stage
  const where = side ?? s.side
  const parts = e.left.length ? e.left : e.right
  const systems = new Set(parts.map((i) => atlas.system[i]))
  // Where it can be seen: in what is on show, or else where most of it belongs
  const homes = parts.map((i) => HOME[atlas.system[i]])
  const share = (k: System) => homes.filter((h) => h === k).length
  const home = homes.find((h) => s.shown.includes(h)) ?? homes.reduce((a, b) => (share(b) > share(a) ? b : a))
  const visible = s.mode === 'explore' && s.shown.some((k) => k === home || (k === 'muscle' && (systems.has('bone') || systems.has('joint'))))
  const shown: System[] = visible ? s.shown : [home]
  // Where no muscles are drawn, bones and whole joints stand free, save for a few deep inside the skull
  const free = (e.kind === 'Bone' || (e.kind === 'Joint' && e.group)) && !shown.includes('muscle')
  const buried = free ? INNER.test(e.name) : atlas.cover(e) > 0.3 || home === 'skin'
  const layer = e.kind === 'Muscle' ? Math.min(...parts.map((i) => atlas.layer[i])) : atlas.layers
  set({
    mode: 'explore', selected: e.index, side: where, shown, around: around ?? (fly ? (buried ? 'clear' : 'solid') : s.around), ...STILL, search: false, hover: null, peel: Math.min(s.peel, layer), solo: null,
  })
  if (fly) d.focus(e, where)
}

/** Work the selected muscle or joint again and again, or stop */
export function pump() {
  const s = get(), d = director
  if (!d || s.selected === null) return
  if (s.pumping) set({ pumping: false })
  else if (d.joint()) turnJoint(s.turn ?? 0, true)
  else if (d.entity(s.selected).muscle) set({ pumping: true, contract: s.contract ?? 0 })
}

/** Take the selected joint to an angle. The first time, the camera turns to where that is seen best. */
export function turnJoint(turn: number, pumping = false) {
  const fresh = get().turn === null
  set({ turn, pumping })
  if (fresh) director?.frameJoint()
}

/** Take up another way in which the selected joint moves */
export function chooseWay(way: number) {
  set({ way, turn: 0 })
  director?.frameJoint()
}

export function clear() {
  set({ selected: null, finding: null, ...STILL, solo: null })
}

export function showSystem(k: System, add = get().combine) {
  const s = get()
  let shown: System[]
  if (add) shown = s.shown.includes(k) ? (s.shown.length > 1 ? s.shown.filter((x) => x !== k) : s.shown) : [...s.shown, k]
  else shown = [k]
  set({ mode: 'explore', shown, peel: (k === 'muscle' || k === 'fascia') && !add ? 0 : s.peel, selected: null, ...STILL, around: s.report ? s.around : 'solid' })
}

/** Depth from the skin (0) over the fascia (1) and through the muscle layers to the bones (layers + 2) */
export function depthOf(layers: number, s = get()): number | null {
  if (s.shown.includes('skin')) return 0
  if (s.shown.includes('fascia')) return 1
  if (s.shown.includes('muscle')) return 2 + s.peel
  if (s.shown.includes('bone')) return 2 + layers
  return null
}

export function setDepth(d: number, layers: number) {
  const s = get()
  const rest = s.shown.filter((k) => !['skin', 'fascia', 'muscle', 'bone'].includes(k))
  const at = d <= 0 ? 'skin' : d < 2 ? 'fascia' : d < 2 + layers ? 'muscle' : 'bone'
  set({ shown: [at, ...rest], peel: at === 'muscle' ? d - 2 : 0 })
}

export function openMode(mode: Mode) {
  const s = get()
  if (mode === s.mode) return
  const patch = { mode, ...STILL, held: false, search: false, hover: null, solo: null }
  if (mode === 'move') set({ ...patch, movement: s.movement ?? 'raise-side', playing: true, around: 'clear' })
  else set({ ...patch, around: s.selected !== null && mode === 'explore' ? s.around : 'solid' })
}

export function openMovement(m: Movement | string, side = get().side, solo: number | null = null) {
  const id = typeof m === 'string' ? m : m.id
  if (!MOVEMENTS.some((x) => x.id === id)) return
  set({ mode: 'move', movement: id, side, solo, playing: true, search: false, ...STILL, around: 'clear' })
}

/** Watch a muscle at work in one of its movements */
export const watchRole = (r: Role, e: Entity, side: Side) => openMovement(r.movement, sideFor(r, side), e.index)

export function sendSignal(e: Entity, side = get().side) {
  set({ mode: 'signals', target: e.index, side, search: false, ...STILL })
}

export function focusVessel(e: Entity, side = get().side) {
  set({ mode: 'blood', vessel: e.index, side, search: false, ...STILL })
}
