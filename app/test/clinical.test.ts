// The names that reports use: pieces of organs, groups of nodes, and places on bones.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { about, atlas, content, her, man } from './data.ts'

const parts = (n: string) => {
  const e = atlas.named(n)
  assert.ok(e, n)
  return [...e.left, ...e.right].sort((a, b) => a - b)
}

test('an organ and its pieces are the same thing', () => {
  const whole: [string, string[]][] = [
    ['Liver', ['Right lobe of liver', 'Left lobe of liver', 'Segment I of liver']],
    ['Pancreas', ['Head of pancreas', 'Body of pancreas', 'Tail of pancreas']],
    ['Thyroid gland', ['Left lobe of thyroid gland', 'Right lobe of thyroid gland', 'Isthmus of thyroid gland']],
    ['Kidney', ['Upper pole of kidney', 'Middle of kidney', 'Lower pole of kidney']],
  ]
  for (const [organ, pieces] of whole) {
    const all = pieces.flatMap(parts).sort((a, b) => a - b)
    assert.equal(new Set(all).size, all.length, `pieces of ${organ} do not overlap`)
    assert.deepEqual(parts(organ).filter((i) => atlas.raw(i).z), all, organ)
  }
})

test('pieces lie where surgeons look for them', () => {
  const at = (n: string) => atlas.box(atlas.named(n)!.left[0])
  // The left of the body is where x grows
  assert.ok(at('Left lobe of thyroid gland')[0] > at('Right lobe of thyroid gland')[0])
  assert.ok(at('Tail of pancreas')[0] > at('Head of pancreas')[0])
  assert.ok(at('Upper pole of kidney')[1] > at('Lower pole of kidney')[1])
  assert.ok(at('Segment II of liver')[0] > at('Segment VI of liver')[0])
  assert.ok(at('Segment VIII of liver')[1] > at('Segment V of liver')[1])
  assert.ok(at('Segment VII of liver')[2] < at('Segment V of liver')[2])
  const bowel = ['Caecum', 'Ascending colon', 'Transverse colon', 'Descending colon', 'Sigmoid colon', 'Rectum', 'Anal canal']
  for (const n of bowel) assert.equal(parts(n).length > 0, true, n)
  assert.ok(at('Rectum')[1] > at('Anal canal')[1] && at('Descending colon')[1] > at('Sigmoid colon')[1])
})

test('tapping a piece gives the whole organ', () => {
  for (const e of atlas.entities) if (e.piece) for (const i of [...e.left, ...e.right]) assert.ok(atlas.of(i) && !atlas.of(i)!.piece, e.title)
})

test('every group and every place stands on structures of the atlas', () => {
  for (const s of content.sets) {
    const on = [atlas, her.atlas].filter((a) => a.named(s.n)?.set)
    assert.ok(on.length && on.every((a) => a.named(s.n)!.group && a.named(s.n)!.left.length), s.n)
    for (const n of s.p) assert.ok(on.every((a) => a.named(n)), `${s.n}: ${n}`)
    assert.ok(about(s.n)?.t, `${s.n} is described`)
  }
  for (const p of content.places) {
    const i = man.parts.findIndex((x) => x.n === p.on && x.s !== 'patch' && x.d !== 'r')
    assert.ok(i >= 0, `${p.n}: ${p.on}`)
    const b = atlas.box(i)
    assert.ok(p.p.every((v, c) => Math.abs(v - b[c]) < b[c + 3] + 0.012), `${p.n} lies on ${p.on}`)
    assert.ok(p.r > 0.005 && p.r < 0.06, p.n)
  }
})

test('levels of the axilla and the neck do not share nodes', () => {
  for (const [region, n] of [['Axillary', 3], ['Neck', 6]] as const) {
    const all = ['I', 'II', 'III', 'IV', 'V', 'VI'].slice(0, n).flatMap((k) => parts(`${region} level ${k} nodes`))
    assert.equal(new Set(all).size, all.length, region)
  }
})
