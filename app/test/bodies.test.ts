// The two bodies: what each has of its own, and that everything shared works on both.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { Atlas, Entity } from '../src/body/atlas.ts'
import { Search } from '../src/body/search.ts'
import { drained } from '../src/case/drain.ts'
import { clean } from '../src/case/format.ts'
import { misfit, patches, resolve } from '../src/case/resolve.ts'
import { FAMOUS } from '../src/ui/ideas.ts'
import { bodyFor, meant } from '../tool/say.ts'
import { about, atlas, bodies, content, her, herWays, ways } from './data.ts'

const his = bodies.male
const all = (e: Entity) => [...e.left, ...e.right]
const only = (a: Atlas, b: Atlas) => a.entities.filter((e) => !b.bySlug.has(e.slug))

test('each body has organs of its own, and none of the other’s', () => {
  const hers = /uter(us|ine)|ovar|vagin|vulva|clitor|lactifer|mammary|glandular tissue of breast/i, him = /penis|testi[sc]|prostat|epididym|ductus deferens|seminal|ejacul|scrot/i
  for (const e of atlas.entities) assert.ok(!hers.test(e.title) || / region$/.test(e.title), e.title)
  for (const e of her.atlas.entities) assert.ok(!him.test(e.title), e.title)
  for (const n of ['Uterus', 'Cervix of uterus', 'Ovary', 'Uterine tube', 'Vagina', 'Vulva', 'Breast', 'Glandular tissue of breast', 'Lactiferous ducts', 'Uterine artery', 'Left ovarian vein', 'Adnexa']) assert.ok(her.atlas.named(n) && !atlas.named(n), n)
  for (const n of ['Prostate', 'Testis', 'Penis', 'Ductus deferens', 'Left testicular vein']) assert.ok(atlas.named(n) && !her.atlas.named(n), n)
  // What both have in a shape of their own
  for (const n of ['Urinary bladder', 'Urethra', 'Ureter', 'Sigmoid colon']) {
    const [a, b] = [atlas, her.atlas].map((x) => all(x.named(n)!))
    assert.ok(a.length && b.length && !a.some((i) => b.includes(i)), n)
  }
})

test('all else is there on both', () => {
  const [a, b] = [only(atlas, her.atlas), only(her.atlas, atlas)]
  for (const e of [...a, ...b]) assert.ok(all(e).some((i) => atlas.raw(i).w), `${e.title} is on one body alone, but made of what both have`)
  for (const m of content.muscles) for (const x of [atlas, her.atlas]) assert.ok(x.named(m.n)?.muscle, m.n)
  for (const [k, r] of Object.entries(content.routes)) for (const i of r.p) assert.ok(atlas.system[i] && her.atlas.system[i], `route ${k}`)
  for (const p of content.places) for (const x of [his, her]) assert.equal(x.names.find(p.n).length, 1, p.n)
})

test('what one of them has of its own is described', () => {
  for (const e of [...only(atlas, her.atlas), ...only(her.atlas, atlas)]) assert.ok(about(e.name)?.t, e.title)
  for (const e of atlas.entities) if (e.kind === 'Fat') assert.ok(about(e.name)?.t, e.title)
})

test('she is built like a woman of common height', () => {
  const at = (x: number, y: number, z: number, skin = 0) => her.carry(Float32Array.from([x, y, z, skin]))
  const top = (name: string, b: typeof his) => Math.max(...all(b.atlas.named(name)!).map((i) => { const r = b.atlas.room(i); return r[1] + r[4] }))
  const [skullHis, skullHer] = [his, her].map((b) => top('Parietal bone', b))
  assert.ok(skullHis > 1.7 && skullHis < 1.85, `${skullHis}`)
  assert.ok(skullHer > 1.5 && skullHer < 1.65, `${skullHer}`)
  // On a shorter body the pelvis is as wide, at the widest place of the hip bone, but the shoulders are not
  const share = (x: number, y: number, z: number) => at(x, y, z)[0] / x
  assert.ok(share(0.1349, 0.9712, 0.0197) > 0.96 && share(0.1736, 1.412, -0.0449) < 0.92)
  // Left and right stay mirror images, and the middle stays in the middle
  const [l, r, m] = [at(0.12, 1.2, 0.05), at(-0.12, 1.2, 0.05), at(0, 1.2, 0.05)]
  assert.ok(Math.abs(l[0] + r[0]) < 1e-6 && Math.abs(l[1] - r[1]) < 1e-6 && Math.abs(m[0]) < 0.0005)
  assert.deepEqual([...his.carry(Float32Array.from([1, 2, 3, 0, 4, 5, 6, 1]))], [1, 2, 3, 4, 5, 6])
})

test('her blood and lymph take the ways the textbooks give', () => {
  const along = (n: string, side: 'l' | 'r' = 'l') => herWays.to(her.atlas.ids(her.atlas.named(n)!, side)[0]).map((s) => her.atlas.raw(s.part).n)
  const inOrder = (names: string[], want: string[]) => { let k = -1; return want.every((w) => (k = names.indexOf(w, k + 1)) >= 0) }
  assert.ok(inOrder(along('Uterine artery'), ['Abdominal aorta', 'Common iliac artery', 'Uterine artery']), along('Uterine artery').join())
  assert.ok(inOrder(along('Right ovarian artery'), ['Abdominal aorta', 'Right ovarian artery']))
  assert.ok(inOrder(along('Left ovarian vein'), ['Left renal vein', 'Left ovarian vein']))
  assert.ok(along('Lymphatic vessels of breast')[0] === 'Thoracic duct' && along('Lymphatic vessels of breast', 'r')[0] === 'Right lymphatic duct')
  const share = (nodes: string, area: string) => drained(her.atlas, herWays, her.atlas.ids(her.atlas.named(nodes)!, 'l'))?.areas.find((a) => a.name === area)?.share ?? 0
  assert.ok(share('Axillary nodes', 'Breast') > 0.6 && share('Parasternal nodes', 'Breast') < 0.5)
  assert.ok(share('Retroperitoneal lymph nodes', 'Ovary') > 0.9)
  assert.equal(share('Axillary nodes', 'Womb'), 0)
  assert.equal(drained(atlas, ways, atlas.ids(atlas.named('Axillary nodes')!, 'l'))!.areas.filter((a) => a.name === 'Breast').length, 1)
})

test('a report finds the body that it is about', () => {
  const of = (...parts: string[]) => bodyFor(clean({ items: parts.map((part) => ({ part, state: 'affected', side: 'left' })) }).value, bodies)
  assert.equal(of('ovary'), 'female')
  assert.equal(of('kidney', 'womb'), 'female')
  assert.equal(of('prostate'), 'male')
  assert.equal(of('breast'), 'female')
  assert.equal(of('kidney', 'liver'), undefined)
  assert.equal(of('warp core'), undefined)
  assert.equal(bodyFor(clean({ body: 'male', items: [{ part: 'breast', side: 'left', state: 'affected' }] }).value, bodies), 'male')
  const lump = clean({ items: [{ part: 'breast', side: 'left', at: 'upper outer', size: '18 mm', state: 'removed' }] }).value
  for (const b of [his, her]) {
    const { items, snags } = resolve(lump, b.names, b.atlas)
    assert.deepEqual(snags, [])
    const [p] = patches(b.atlas, items[0])
    assert.ok(p.dir[0] > 0 && p.dir[1] > 0, 'up and out')
  }
  assert.equal(misfit(resolve(lump, her.names, her.atlas)), 0)
})

test('names that mean something else on each body are told apart', () => {
  assert.deepEqual(meant('breast', bodies).map((m) => [m.sex, m.found[0].entity.title]), [['female', 'Breast'], ['male', 'Mammary region']])
  assert.deepEqual(meant('womb', bodies).map((m) => [m.sex, m.found[0].entity.title]), [['female', 'Uterus']])
  assert.deepEqual(meant('gallbladder', bodies).map((m) => m.sex), [undefined])
  assert.deepEqual(meant('womb', bodies, 'male'), [])
})

test('search offers what the other body has, and says so', () => {
  const search = new Search(atlas, FAMOUS, her.atlas)
  const [first] = search.find('ovary')
  assert.ok(first.type === 'entity' && first.entity.title === 'Ovary' && first.only === 'female')
  const [liver] = search.find('liver')
  assert.ok(liver.type === 'entity' && liver.only === undefined)
})
