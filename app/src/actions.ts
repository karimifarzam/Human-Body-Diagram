// Things a person can do. Controls, search, links and gestures all go through here.
import type { Entity, Sex, Side } from './body/atlas.ts'
import { inFat, WRAPS } from './body/looks.ts'
import { HOME, type System } from './body/systems.ts'
import type { Director } from './director.ts'
import { MOVEMENTS, type Movement } from './move/library.ts'
import type { Role } from './move/roles.ts'
import { sideFor } from './move/roles.ts'
import { get, set, STILL, type Around, type Mode } from './store.ts'

let director: Director | null = null
export const attach = (d: Director | null) => void (director = d)
export const theDirector = () => director

let wanted: Sex = 'male'
/**
 * Turn into the other body. What is selected stays so if that body has it. `own`: the person chose it, and will
 * find it again next time. Settles once the body is on show, and gives false if it did not arrive.
 */
export async function showBody(body: Sex, own = false): Promise<boolean> {
  const d = director
  if (own) set({ own: body, missed: false })
  wanted = body
  if (!d) return false
  if (get().body !== body && body === 'female') {
    set({ coming: true })
    try {
      await d.stage.fetchHer()
    } catch {
      if (wanted === body) set({ coming: false, missed: true, own: get().body })
      return false
    }
    // The person may have changed their mind while it was on its way
    if (wanted !== body || director !== d) return false
  }
  if (get().body !== body) {
    const was = d.stage.atlas
    d.stage.become(body)
    const s = get(), now = d.stage.atlas
    const same = (i: number | null) => (i === null ? null : now.bySlug.get(was.entities[i].slug)?.index ?? null)
    const selected = same(s.selected)
    set({ body, coming: false, hover: null, selected, vessel: same(s.vessel), target: same(s.target), solo: same(s.solo), ...(selected === null && s.selected !== null ? STILL : {}) })
  } else set({ coming: false })
  return true
}

/** Do something with a structure, on the body that has it */
function on(e: Entity, then: () => void) {
  const d = director
  if (!d) return
  const here = () => d.stage.atlas.entities[e.index] === e
  if (here()) then()
  else void showBody(d.stage.atlas.sex === 'male' ? 'female' : 'male').then((there) => there && here() && then())
}

const INNER = /sphenoid|ethmoid|vomer|palatine|concha|septal|sinus|arytenoid|corniculate/i

/** `fly`: the camera goes there. `there`: picked in the picture itself, where it can be seen. */
interface How { side?: Side; fly?: boolean; around?: Around; there?: boolean }

/** Look at one structure. Links and search fly there; a tap in the scene leaves the camera alone, and what is on show. */
export const select = (e: Entity, how: How = {}) => on(e, () => choose(e, how))

function choose(e: Entity, { side, fly = true, around, there = false }: How) {
  const d = director!
  const s = get()
  const { atlas } = d.stage
  const where = side ?? s.side
  const parts = e.left.length ? e.left : e.right
  const systems = new Set(parts.map((i) => atlas.system[i]))
  // Where it can be seen: in what is on show, or else where most of it belongs
  const homes = parts.map((i) => (s.shown.includes('fat') && inFat(atlas, i) ? 'fat' : HOME[atlas.system[i]]))
  const share = (k: System) => homes.filter((h) => h === k).length
  const home = homes.find((h) => s.shown.includes(h)) ?? homes.reduce((a, b) => (share(b) > share(a) ? b : a))
  const visible = there || s.mode === 'explore' && s.shown.some((k) => k === home || (k === 'muscle' && (systems.has('bone') || systems.has('joint'))))
  const shown: System[] = visible ? s.shown : [home]
  // Where no muscles are drawn, bones and whole joints stand free, save for a few deep inside the skull
  const free = (e.kind === 'Bone' || (e.kind === 'Joint' && e.group)) && !shown.includes('muscle')
  // Layers that are off stay off: the picked muscle is drawn whole at any depth, and nothing much covers it once
  // those over it are gone
  const peel = shown.includes('muscle') && !s.shown.includes('muscle') ? 0 : s.peel
  const bare = e.kind === 'Muscle' && peel > 0 && parts.every((i) => atlas.layer[i] <= peel)
  const buried = free ? INNER.test(e.name) : (!bare && atlas.cover(e) > (home === 'organ' ? 0.17 : 0.3)) || home === 'skin' || home === 'fat'
  set({
    mode: 'explore', selected: e.index, side: where, shown, around: around ?? (fly ? (buried ? 'clear' : 'solid') : s.around), ...STILL, search: false, hover: null, peel, solo: null,
  })
  if (fly) d.focus(e, where, { glass: !around })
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
  set({ mode: 'explore', shown, peel: (k === 'muscle' || k === 'fascia' || k === 'fat') && !add ? 0 : s.peel, selected: null, ...STILL, around: s.report ? s.around : 'solid' })
}

/** Depth from the skin (0) over the coverings under it and through the muscle layers to the bones, which come last */
export function depthOf(layers: number, s = get()): number | null {
  const wrap = WRAPS.findIndex((k) => s.shown.includes(k))
  if (wrap >= 0) return wrap
  if (s.shown.includes('muscle')) return WRAPS.length + s.peel
  if (s.shown.includes('bone')) return WRAPS.length + layers
  return null
}

export function setDepth(d: number, layers: number) {
  const s = get()
  const rest = s.shown.filter((k) => !WRAPS.includes(k) && k !== 'muscle' && k !== 'bone')
  const at = WRAPS[Math.max(0, d)] ?? (d < WRAPS.length + layers ? 'muscle' : 'bone')
  set({ shown: [at, ...rest], peel: at === 'muscle' ? d - WRAPS.length : 0 })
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

export const sendSignal = (e: Entity, side = get().side) => on(e, () => set({ mode: 'signals', target: e.index, side, search: false, ...STILL }))

export const focusVessel = (e: Entity, side = get().side) => on(e, () => set({ mode: 'blood', vessel: e.index, side, search: false, ...STILL }))
