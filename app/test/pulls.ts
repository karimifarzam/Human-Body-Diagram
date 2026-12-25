// Writes for every muscle the poses its slider goes through in the app, from rest to full contraction, for the
// engine's `pull` check: node test/pulls.ts > pulls.json
import { moment, pose } from '../src/move/run.ts'
import { roles, sideFor } from '../src/move/roles.ts'
import { atlas, man } from './data.ts'

const out = atlas.entities.filter((e) => e.muscle).flatMap((e) => {
  const r = roles(e.title)[0]
  const parts = [...new Set(atlas.ids(e, 'l').map((i) => man.parts[i].n))]
  return r ? [{ name: e.title, movement: r.movement.id, parts, poses: [0, 0.25, 0.5, 0.75, 1].map((k) => pose(r.movement, moment(r.movement, k), sideFor(r, 'l'))) }] : []
})
console.log(JSON.stringify(out))
