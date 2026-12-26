// A medical report on the body: what it may hold, which structures its words mean, and where they lie.
import assert from 'node:assert/strict'
import { deflateRawSync } from 'node:zlib'
import { test } from 'node:test'
import { drained } from '../src/case/drain.ts'
import { EXAMPLE } from '../src/case/example.ts'
import { clean, LIMITS, plain, quick, read, sizeOf, wrap, type Case } from '../src/case/format.ts'
import { Names } from '../src/case/names.ts'
import { middle, patches, resolve } from '../src/case/resolve.ts'
import { spread } from '../src/case/spread.ts'
import { about, atlas, bodies, her, herWays, ways } from './data.ts'

const names = new Names(atlas)
names.latin((e) => about(e.name)?.l)
const make = (...items: Partial<Case['items'][number]>[]) => clean({ title: 'x', items: items.map((i) => ({ state: 'affected', ...i })) }).value
const show = (...items: Partial<Case['items'][number]>[]) => resolve(make(...items), names, atlas)

test('a case takes the words people use and says what it cannot use', () => {
  const { value, problems } = clean({
    title: ' Hip\u202e ', items: [
      { part: 'Femoral head', side: 'R', state: 'resected' }, { name: 'Acetabulum', side: 'right', status: 'replaced', note: 'x' }, { part: 'Liver', state: 'eaten' }, { state: 'removed' }, 'Spleen',
      { part: 'Kidney', side: 'up', state: 'at risk', size: 'big' },
    ],
  })
  assert.equal(value.title, 'Hip')
  assert.equal(value.when, 'planned')
  assert.deepEqual(value.items.slice(0, 2), [{ part: 'Femoral head', side: 'right', state: 'removed' }, { part: 'Acetabulum', side: 'right', state: 'repaired', note: 'x' }])
  assert.equal(value.items[4].state, 'risk')
  assert.equal(problems.length, 5, problems.join('\n'))
  assert.equal(clean({ items: [{ part: 'Liver', state: 'affected' }] }).value.when, 'now')
  assert.equal(clean(null).problems.length, 1)
  assert.equal(clean({ items: Array(200).fill({ part: 'Liver', state: 'affected' }) }).value.items.length, LIMITS.items)
})

test('sizes are read as reports write them', () => {
  for (const [x, cm] of [['14 mm', 1.4], ['2.3 cm', 2.3], ['2,3 x 1,8 cm', 2.3], ['8x5x4mm', 0.8], [3, 3], ['about 1 inch', 2.54], ['large', undefined], [0, undefined]] as const) assert.equal(sizeOf(x) && Math.round(sizeOf(x)! * 100) / 100, cm, String(x))
})

test('a link brings back what was put in, compressed or plain', async () => {
  const json = JSON.stringify(EXAMPLE)
  for (const link of [plain(EXAMPLE), wrap(deflateRawSync(json)), `case=${encodeURIComponent(json)}`, `#case=${json}`]) {
    const got = await read(link)
    assert.deepEqual(got?.value, EXAMPLE)
    assert.deepEqual(got?.problems, [])
  }
  // Split by a mail program, with the full stop of a sentence behind it
  const code = wrap(deflateRawSync(json))
  assert.deepEqual((await read(`${code.slice(0, 40)}\n${code.slice(40)}.`))?.value, EXAMPLE)
  assert.equal(await read('#levator-scapulae'), null)
  await assert.rejects(read(code.slice(0, 60)))
  await assert.rejects(read(wrap(deflateRawSync(' '.repeat(LIMITS.bytes + 1)))))
})

test('an item fits on one line, and a case in a link that a person could write', async () => {
  assert.deepEqual(quick('Lump = left lobe of thyroid gland, 2.3 cm: Seen in March: grows'), { part: 'left lobe of thyroid gland', label: 'Lump ', size: '2.3 cm', note: ' Seen in March: grows' })
  assert.deepEqual(quick('L5/S1 disc, left, back, 7 mm'), { part: 'L5/S1 disc', side: 'left', at: 'back', size: '7 mm' })
  assert.deepEqual(quick('Tibia, right, distal third, about 2,5 x 1,5 cm'), { part: 'Tibia', side: 'right', at: 'distal third', size: 'about 2.5 x 1.5 cm' })
  assert.deepEqual(quick('Spleen'), { part: 'Spleen' })
  const got = await read('#case?title=Left+armpit%2C+surgery&when=planned&removed=left+axillary+level+I+nodes&removed=axillary%20level%20II%20nodes,%20left:%20Behind%20the%20muscle&close+by=left long thoracic nerve&colour=red')
  assert.deepEqual(got?.value, {
    title: 'Left armpit, surgery', when: 'planned', items: [
      { part: 'left axillary level I nodes', state: 'removed' }, { part: 'axillary level II nodes', side: 'left', state: 'removed', note: 'Behind the muscle' }, { part: 'left long thoracic nerve', state: 'risk' },
    ],
  })
  assert.equal(got?.problems.length, 1)
  assert.deepEqual(resolve(got!.value, names, atlas).snags, [])
})

test('report words mean the right structures', () => {
  const want: Record<string, string> = {
    'level II axillary lymph nodes': 'Axillary level II nodes', 'Rt. kidney': 'Kidney', 'L4/5 disc': 'Intervertebral disc L4-L5', 'L5-S1': 'Intervertebral disc L5-S1', ACL: 'Anterior cruciate ligament',
    gallbladder: 'Gallbladder', oesophagus: 'Oesophagus', esophagus: 'Oesophagus', 'rotator cuff': 'Rotator cuff', 'C6': 'Vertebra C6', 'CN VII': 'Facial nerve (VII)', 'shin bone': 'Tibia', 'femoral neck': 'Femur', 'supraspinatus tendon': 'Supraspinatus',
    IJV: 'Internal jugular vein', 'right EJV': 'External jugular vein', SMV: 'Superior mesenteric vein', GSV: 'Great saphenous vein', TFL: 'Tensor fasciae latae', 'level IIA lymph nodes': 'Neck level II nodes', 'left level Vb nodes': 'Neck level V nodes',
    // An artery of the gut, and not the layer under the skin of the face, whether there is one or more
    SMA: 'Superior mesenteric artery', SMAs: 'Superior mesenteric artery', SMAS: 'Superficial musculoaponeurotic system', smas: 'Superficial musculoaponeurotic system',
    'segment VII of the liver': 'Segment VII of liver', 'left adrenal': 'Suprarenal gland', 'para-aortic lymph nodes': 'Retroperitoneal lymph nodes', 'ascending colon': 'Ascending colon', 'greater trochanter': 'Femur', 'Achilles tendon': 'Triceps surae',
  }
  for (const [said, title] of Object.entries(want)) {
    const found = names.find(said)
    if (said === 'Achilles tendon') assert.ok(found.length === 1 && found[0].entity.muscle, said)
    else assert.deepEqual(found.map((m) => m.entity.title), [title], said)
  }
  // Two things of that name, or nothing of the kind here: no guess
  for (const said of ['meniscus', 'sentinel node', 'vocal cord', 'flexor retinaculum', 'the thing', 'nerve', 'left', '', 'level III nodes', 'left level II lymph nodes', 'level 4 nodes', 'ICA', 'PV']) assert.deepEqual(names.find(said), [], said)
})

test('sides, places and lists', () => {
  const [kidney] = show({ part: 'left kidney', at: 'upper' }).items
  assert.equal(kidney.side, 'l')
  assert.ok(kidney.parts.every((i) => atlas.sideOf[i] === 1))
  assert.equal(show({ part: 'kidney' }).snags[0].kind, 'both')
  assert.equal(show({ part: 'left kidney', side: 'right' }).snags[0].kind, 'side')
  assert.equal(show({ part: 'liver', at: 'sideways' }).snags[0].kind, 'place')
  assert.equal(show({ part: 'warp core' }).snags[0].kind, 'unknown')
  assert.equal(show({ part: 'thyroid gland', side: 'left' }).items[0].entity.title, 'Left lobe of thyroid gland')
  assert.equal(show({ part: 'Left lobe of thyroid gland' }).items[0].title, 'Left lobe of thyroid gland')
  assert.deepEqual(show({ part: 'axillary lymph nodes levels I to III', side: 'left' }).items.map((i) => i.title), ['Axillary level I nodes', 'Axillary level II nodes', 'Axillary level III nodes'])
  const both = show({ part: 'kidney', side: 'both', label: 'cysts', size: 2 }).items[0]
  assert.ok(both.side === 'both' && both.label === 'Cysts' && new Set(both.parts.map((i) => atlas.sideOf[i])).size === 2)
})

test('marks and findings lie on what they belong to', () => {
  const asked = [
    { part: 'Femoral neck', side: 'right' }, { part: 'L5/S1 disc', side: 'left', at: 'back' }, { part: 'Supraspinatus tendon', side: 'left' }, { part: 'Tibia', side: 'left', at: 'distal third' }, { part: 'Liver', at: 'segment VI' }, { part: 'Urinary bladder', at: 'back' },
    { part: 'Medial meniscus', side: 'right', at: 'posterior horn' }, { part: 'S1 nerve root', side: 'left' },
  ] as const
  const { items, snags } = show(...asked)
  assert.deepEqual(snags, [])
  assert.equal(items.length, asked.length)
  for (const i of items) {
    if (i.spot) assert.ok(patches(atlas, i).length, i.title)
    for (const p of patches(atlas, i)) {
      const { c, h } = atlas.raw(p.part)
      assert.ok([0, 1, 2].every((k) => Math.abs(p.at[k] - c[k]) < h[k] + 0.02), `${i.title}: mark`)
    }
    const { part, at } = middle(atlas, i), b = atlas.box(part)
    assert.ok(i.parts.includes(part) && [0, 1, 2].every((k) => Math.abs(at[k] - b[k]) < b[k + 3] + 0.02), `${i.title}: middle`)
    if (i.side === 'r') assert.ok(at[0] < 0, `${i.title} is on the right`)
  }
  // Behind and to the left of the middle of the disc
  const [disc] = patches(atlas, items[1])
  assert.ok(disc.dir[2] < 0 && disc.dir[0] > 0)
})

test('the example can be shown as it is, on either body', () => {
  for (const [sex, w] of [['female', herWays], ['male', ways]] as const) {
    const { items, snags } = resolve(EXAMPLE, bodies[sex].names, bodies[sex].atlas)
    assert.deepEqual(snags, [])
    assert.equal(items.length, EXAMPLE.items.length)
    const out = drained(bodies[sex].atlas, w, items.filter((i) => i.state === 'removed').flatMap((i) => i.parts))!
    const breast = out.areas.filter((a) => /^Breast/.test(a.name))
    assert.ok(breast.length === 1 && breast[0].share > 0.6 && breast[0].share < 0.9, `${sex}: ${breast[0]?.share}`)
  }
  assert.equal(EXAMPLE.body, 'female')
  assert.equal(her.atlas.named('Breast')?.kind, 'Organ')
  const { items } = resolve(EXAMPLE, names, atlas)
  const out = drained(atlas, ways, items.filter((i) => i.state === 'removed').flatMap((i) => i.parts))!
  const share = (n: RegExp) => out.areas.find((a) => n.test(a.name))?.share ?? 0
  assert.ok(share(/arm and hand/) > 0.95 && share(/^Breast/) === 0.8)
  assert.ok(out.areas.every((a) => a.side === 'l'), 'only on the left')
  assert.equal(share(/leg/), 0)
  assert.equal(drained(atlas, ways, atlas.named('Liver')!.left), null)
})

test('labels keep their order and their distance', () => {
  const y = spread([100, 102, 104, 300, 301], 20, 0, 1000)
  y.forEach((v, i) => i && assert.ok(v - y[i - 1] >= 20 - 1e-9))
  assert.ok(Math.abs((y[0] + y[1] + y[2]) / 3 - 102) < 1e-9, 'around where they belong')
  assert.deepEqual(spread([5, 6], 20, 10, 100), [10, 30])
  assert.deepEqual(spread([99, 100], 20, 10, 100), [80, 100])
  assert.deepEqual(spread([], 20, 0, 100), [])
})

test('what a group is made of', () => {
  const of = (n: string) => atlas.members(atlas.named(n)!).map((e) => e.title)
  assert.deepEqual(of('Lumbar vertebrae'), [1, 2, 3, 4, 5].map((n) => `Vertebra L${n}`))
  assert.deepEqual(of('Rotator cuff'), ['Infraspinatus', 'Subscapularis', 'Supraspinatus', 'Teres minor'])
  assert.equal(of('Thyroid gland').length, 3)
  assert.ok(of('Axillary nodes').every((n) => !/level/.test(n)))
  assert.deepEqual(of('Spleen'), [])
})
