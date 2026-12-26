import assert from 'node:assert/strict'
import { test } from 'node:test'
import { compose, type Scene } from '../src/body/looks.ts'
import { atlas } from './data.ts'

const scene = (focus: number[], around: Scene['around']): Scene => ({ shown: ['muscle'], peel: 0, deep: false, focus, cast: [], around, reveal: 99, firm: ['bone', 'joint'], patches: [] })
/** How one structure of the left or right side is drawn: solid, as glass, or not at all */
const drawn = (s: Scene, name: string, side: 'l' | 'r') => {
  const out = compose(atlas, s, new Float32Array(atlas.man.count * 4))
  const [i] = atlas.ids(atlas.named(name)!, side)
  return out[i * 4] ? 'solid' : out[i * 4 + 1] ? 'glass' : 'none'
}

test('what hides a muscle in hand turns to glass, joint capsules included', () => {
  const capsule = 'Articular capsule of glenohumeral joint'
  for (const side of ['l', 'r'] as const) {
    const muscle = atlas.ids(atlas.named('Subscapularis')!, side), other = side === 'l' ? 'r' : 'l'
    assert.equal(drawn(scene(muscle, 'clear'), 'Subscapularis', side), 'solid')
    assert.equal(drawn(scene(muscle, 'clear'), capsule, side), 'glass')
    assert.equal(drawn(scene(muscle, 'clear'), capsule, other), 'solid', 'the other shoulder stays as it is')
    assert.equal(drawn(scene(muscle, 'clear'), 'Humerus', side), 'solid')
    assert.equal(drawn(scene(muscle, 'clear'), 'Deltoid', side), 'glass')
    assert.equal(drawn(scene(muscle, 'solid'), capsule, side), 'solid')
    assert.equal(drawn(scene(muscle, 'hidden'), capsule, side), 'none')
  }
})

test('the organs show the bowel, and the apron of fat over it only when it is asked for', () => {
  const organs = (focus: number[] = []): Scene => ({ ...scene(focus, 'solid'), shown: ['organ'], firm: [] })
  const apron = atlas.ids(atlas.named('Greater omentum')!, 'both')
  assert.ok(apron.length)
  assert.equal(drawn(organs(), 'Greater omentum', 'l'), 'none')
  for (const n of ['Ileum', 'Jejunum', 'Transverse colon', 'Stomach', 'Liver']) assert.equal(drawn(organs(), n, 'l'), 'solid', n)
  assert.equal(drawn(organs(atlas.ids(atlas.named('Ileum')!, 'both')), 'Greater omentum', 'l'), 'none')
  assert.equal(drawn(organs(apron), 'Greater omentum', 'l'), 'solid')
})
