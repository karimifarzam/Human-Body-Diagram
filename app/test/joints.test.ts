import assert from 'node:assert/strict'
import { test } from 'node:test'
import { bent, jointOf, JOINTS, least, midline, movers, sideAt, swingAt, swingOf, turnAt, wayOf } from '../src/move/joints.ts'
import { MOVEMENTS } from '../src/move/library.ts'
import type { Side } from '../src/move/run.ts'
import { UNITS } from '../src/move/units.ts'
import { atlas, man } from './data.ts'

const range = new Map(man.dofs.map((d) => [d.name, d]))
const bones = new Set(man.parts.filter((p) => p.s === 'bone').map((p) => p.n))
const all = JOINTS.flatMap((j) => j.ways.map((w) => ({ j, w, at: `${j.id} ${w.name}` })))
const engine = (w: (typeof all)[number]['w'], side: Side) => (midline(w) ? w.angle : `${w.angle}.${side}`)

test('every way of every joint stays inside what the rig can do', () => {
  for (const { w, at } of all) for (const side of ['l', 'r'] as Side[]) for (let i = 0; i <= 40; i++) {
    const v = least(w) + ((w.up.to - least(w)) * i) / 40
    for (const [angle, deg] of Object.entries(bent(w, v, side))) {
      const d = range.get(angle)
      assert.ok(d, `${at}: no joint angle called ${angle}`)
      assert.ok(deg >= d.min - 0.01 && deg <= d.max + 0.01, `${at} at ${v.toFixed(0)}: ${angle} ${deg.toFixed(1)} outside ${d.min} to ${d.max}`)
    }
  }
})

test('the angle on show is the angle that was asked for', () => {
  for (const { w, at } of all) for (const v of [least(w), 0, w.up.to / 2, w.up.to]) {
    const p = bent(w, v, 'r')
    const read = (angle: string) => p[midline(w) ? angle : `${angle}.r`] ?? 0
    const got = w.read ? w.read(read) : read(w.angle)
    assert.ok(Math.abs(got - v) < 0.01, `${at}: asked for ${v}, shows ${got}`)
    assert.ok(range.has(engine(w, 'l')), at)
  }
})

test('every joint names bones and movements that exist', () => {
  for (const { w, at } of all) {
    for (const n of [...w.frame, ...(w.tip ? [w.tip] : [])]) assert.ok(bones.has(n), `${at}: no bone called ${n}`)
    for (const t of [w.up, w.down]) {
      if (!t) continue
      assert.ok(typeof t.by !== 'string' || MOVEMENTS.some((m) => m.id === t.by), `${at}: no movement called ${t.by}`)
      const crew = movers(w, t, sideAt(w, t.to, 'l'))
      assert.ok(crew.length > 0, `${at}: nothing drives ${t.name}`)
      for (const p of crew) assert.ok(UNITS[p.unit] ?? atlas.named(p.unit)?.muscle, `${at}: no muscle called ${p.unit}`)
    }
  }
})

test('every bone that moves, and every movable joint, has its control', () => {
  // Joints that give by no more than a degree or two, and teeth of the upper jaw
  const still = /sacro-iliac|pubic|pelvi|sacrotuberous|sacrospinous|obturator|triradiate|skull|cranial|pterygospinous|^upper |teeth|nasal|(alar|auricular) cartilage/i
  const path = (i: number) => (man.groups[atlas.raw(i).g] ?? []).join(' ')
  for (const e of atlas.entities) {
    if (e.kind !== 'Bone' && e.kind !== 'Joint') assert.equal(jointOf(atlas, e), null, e.title)
    else if (!still.test(`${e.name}`) && !still.test(path(e.left[0]))) assert.ok(jointOf(atlas, e), `${e.title}: ${path(e.left[0])}`)
  }
  const at = (n: string) => jointOf(atlas, atlas.named(n)!)?.id
  assert.deepEqual(['Femur', 'Tibia', 'Patella', 'Atlas (C1)', 'Vertebra L3', 'Scaphoid bone', 'Anterior cruciate ligament', 'Hip joint', 'Mandible', 'Radius'].map(at), ['hip', 'knee', 'knee', 'neck', 'spine', 'wrist', 'knee', 'hip', 'jaw', 'forearm'])
})

test('a joint left to play covers its whole range and starts where it is', () => {
  for (const { w, at } of all) {
    const seen = Array.from({ length: 101 }, (_, i) => swingAt(w, i / 100))
    assert.ok(Math.abs(Math.min(...seen) - least(w)) < 1e-6 && Math.abs(Math.max(...seen) - w.up.to) < 1e-6, at)
    for (const v of [least(w), 0, w.up.to]) assert.ok(Math.abs(swingAt(w, swingOf(w, v)) - v) < 1e-6, at)
    assert.equal(turnAt(w, w.up.to).share, 1)
    if (least(w) < 0) assert.equal(turnAt(w, least(w)).share, 1)
  }
})

test('a movement shows the pivot of its main joint', () => {
  const main: Record<string, string> = { 'raise-side': 'shoulder.out', 'raise-front': 'shoulder.forward', curl: 'elbow.flex', 'knee-lift': 'hip.flex', 'knee-bend': 'knee.flex', fist: 'finger3.ip', nod: 'neck.flex', 'heel-raise': 'ankle.dorsiflex', shrug: 'clavicle.lift' }
  for (const m in main) assert.equal(wayOf(m)?.angle, main[m], m)
  assert.equal(wayOf('walk'), undefined)
})
