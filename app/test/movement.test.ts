import assert from 'node:assert/strict'
import { test } from 'node:test'
import { MOVEMENTS } from '../src/move/library.ts'
import { cast, effort, loadable, pose, type Side } from '../src/move/run.ts'
import { ecg, litresPerMinute, phases, strokeVolume } from '../src/flow/heart.ts'
import { man } from './data.ts'

const range = new Map(man.dofs.map((d) => [d.name, d]))
const steps = Array.from({ length: 49 }, (_, i) => i / 48)

test('joints stay inside their range in every movement', () => {
  for (const m of MOVEMENTS) for (const side of ['l', 'r'] as Side[]) for (const t of steps) {
    for (const [dof, deg] of Object.entries(pose(m, t, side))) {
      const d = range.get(dof)
      assert.ok(d, `${m.id}: no joint angle called ${dof}`)
      assert.ok(deg >= d.min - 0.6 && deg <= d.max + 0.6, `${m.id} at ${t.toFixed(2)}: ${dof} ${deg.toFixed(1)} outside ${d.min} to ${d.max}`)
    }
  }
})

test('a movement ends where it began', () => {
  for (const m of MOVEMENTS) {
    const a = pose(m, 0, 'l'), b = pose(m, 1, 'l')
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) assert.ok(Math.abs((a[k] ?? 0) - (b[k] ?? 0)) < 0.5, `${m.id}: ${k}`)
  }
})

test('effort stays between rest and full, and grows with the load', () => {
  for (const m of MOVEMENTS) for (const p of cast(m, 'l')) {
    const top = (load: 'none' | 'light' | 'heavy') => Math.max(...steps.map((t) => effort(m, p, t, load)))
    for (const load of ['none', 'light', 'heavy'] as const) assert.ok(top(load) <= 1 && top(load) > 0, `${m.id}: ${top(load)}`)
    if (loadable(m) && p.role !== 'yield') assert.ok(top('heavy') >= top('light') && top('light') >= top('none'), m.id)
  }
})

test('the heart keeps to physiology', () => {
  for (const bpm of [45, 68, 100, 160, 190]) {
    const p = phases(bpm)
    assert.deepEqual(p.map((x) => x.name), ['Atria', 'Ventricles', 'Filling'])
    assert.ok(p[0].from < p[1].from && p[1].from < p[2].from && p[2].from < 1)
    // The tall spike announces the ventricles
    const peak = steps.concat(steps.map((t) => t + 1 / 96)).reduce((a, t) => (ecg(t, bpm) > ecg(a, bpm) ? t : a), 0)
    assert.ok(Math.abs(peak - p[1].from) < 0.08, `spike at ${peak}, ventricles from ${p[1].from}`)
  }
  assert.ok(litresPerMinute(68, 'male') > 4 && litresPerMinute(68, 'male') < 6)
  assert.ok(litresPerMinute(160, 'male') > 13 && litresPerMinute(160, 'male') < 22)
  assert.ok(strokeVolume(68, 'male') > 60 && strokeVolume(68, 'male') < 90)
  assert.ok(strokeVolume(68, 'female') > 48 && litresPerMinute(68, 'female') > 3.5 && litresPerMinute(160, 'female') > 10)
})
