// Writes every movement at its start and its peak, and a stride in eight steps, for the engine's
// `strain` check: node test/poses.ts > poses.json
import { MOVEMENTS } from '../src/move/library.ts'
import { pose } from '../src/move/run.ts'

const out = MOVEMENTS.flatMap((m) =>
  (m.cycle ? [0, 1, 2, 3, 4, 5, 6, 7].map((i) => i / 8) : [0, 0.48]).map((t) => ({ name: `${m.id} ${t.toFixed(2)}`, dofs: pose(m, t, 'l') })))
console.log(JSON.stringify(out))
