// Which movements a muscle takes part in, and which one shows it best.
import { MOVEMENTS, type Movement } from './library.ts'
import { other, type Side } from './run.ts'
import { UNITS, WHOLE } from './units.ts'

export interface Role {
  movement: Movement
  weight: number
  /** works on the side the body turns or bends away from */
  across: boolean
  /** names of the muscle parts that do it, when the muscle is split */
  units: string[]
}

// Where the heaviest job is not the most telling one
const BEST: Record<string, string> = {
  Sternocleidomastoid: 'turn-head', Trapezius: 'shrug', 'Levator scapulae': 'shrug', Deltoid: 'raise-side', 'Pectoralis major': 'hug', 'Latissimus dorsi': 'draw-back',
  'Biceps brachii': 'curl', 'External oblique': 'twist', 'Internal oblique': 'side-bend', 'Gluteus maximus': 'kick-back', 'Gluteus minimus': 'leg-out', 'Rectus femoris': 'knee-straight',
  'Flexor carpi radialis': 'wrist-bend', 'Flexor carpi ulnaris': 'wrist-bend', 'Extensor carpi radialis longus': 'wrist-back', 'Extensor carpi ulnaris': 'wrist-back',
  'Tensor fasciae latae': 'leg-out', 'Transversus abdominis': 'breathe-out', Digastric: 'open-mouth', Multifidus: 'straighten-back', 'Scalenus anterior': 'tilt-head',
}

const table = new Map<string, Role[]>()
for (const m of MOVEMENTS) {
  for (const [weights, across] of [[m.work, false], [m.across ?? {}, true]] as const) {
    for (const unit in weights) {
      const name = WHOLE[unit] ?? unit
      if (!table.has(name)) table.set(name, [])
      const list = table.get(name)!
      const had = list.find((r) => r.movement === m)
      if (had) {
        if (weights[unit] > had.weight) Object.assign(had, { weight: weights[unit], across })
        if (UNITS[unit]) had.units.push(unit)
      } else list.push({ movement: m, weight: weights[unit], across, units: UNITS[unit] ? [unit] : [] })
    }
  }
}
for (const [name, list] of table) {
  list.sort((a, b) => b.weight - a.weight)
  const i = list.findIndex((r) => r.movement.id === BEST[name])
  if (i > 0) list.unshift(...list.splice(i, 1))
}

/** Movements a muscle helps with, the most telling first */
export const roles = (muscle: string): Role[] => table.get(muscle) ?? []

/** Side to run a movement on so that the muscle on `side` does the work */
export const sideFor = (r: Role, side: Side): Side => (r.across ? other(side) : side)
