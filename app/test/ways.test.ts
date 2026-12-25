import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { Side } from '../src/body/atlas.ts'
import { drained } from '../src/case/drain.ts'
import type { Stop } from '../src/flow/ways.ts'
import { about, atlas, her, herWays, man, ways } from './data.ts'

const end = (way: Stop[]) => way.at(-1)?.metres ?? 0
/** The longest way to a structure, and the names along it from the heart or the neck on */
const to = (name: string, side: Side) => {
  const way = atlas.ids(atlas.named(name)!, side).map((i) => ways.to(i)).reduce((a, b) => (end(b) > end(a) ? b : a))
  const names = way.map((s) => atlas.raw(s.part).n)
  return { way, names: names.filter((n, i) => n !== names[i - 1]) }
}
/** Whether these come in this order, whatever else lies between them */
const inOrder = (names: string[], want: string[]) => {
  let at = -1
  return want.every((w) => (at = names.indexOf(w, at + 1)) >= 0)
}

test('every vessel starts at the heart, the portal vein or the neck', () => {
  const start = { artery: /^(Ascending aorta|Bifurcation of pulmonary trunk)$/, vein: /vena cava|pulmonary vein$|^Coronary sinus$|^Hepatic portal vein$/, lymph: /^(Thoracic duct|Right lymphatic duct)$/ }
  for (const [{ system, raw }, w] of [[atlas, ways], [her.atlas, herWays]] as const) for (let i = 0; i < man.count; i++) {
    const want = start[system[i] as keyof typeof start], way = want ? w.to(i) : [], nameOf = (k: number) => raw.call(atlas, k).n
    if (way.length) assert.match(nameOf(way[0].part), want, nameOf(i))
  }
})

test('blood takes the way the textbooks give', () => {
  const arteries: [string, Side, string[]][] = [
    ['Radial artery', 'l', ['Aortic arch', 'Left subclavian artery', 'Axillary artery', 'Brachial artery', 'Radial artery']],
    ['Radial artery', 'r', ['Aortic arch', 'Brachiocephalic trunk', 'Right subclavian artery', 'Axillary artery', 'Brachial artery', 'Radial artery']],
    ['Dorsalis pedis artery', 'l', ['Thoracic aorta', 'Abdominal aorta', 'Common iliac artery', 'External iliac artery', 'Femoral artery', 'Popliteal artery', 'Anterior tibial artery']],
    ['Common hepatic artery', 'l', ['Abdominal aorta', 'Coeliac trunk']],
  ]
  for (const [name, side, want] of arteries) assert.ok(inOrder(to(name, side).names, want), `${name} ${side}: ${to(name, side).names.join(' > ')}`)
})

test('ways are unbroken and as long as a person has them', () => {
  const under = 'Superficial lymphatic vessels of '
  const known = [
    ['Dorsalis pedis artery', 'l', 1.4, 1.8], ['Radial artery', 'r', 0.7, 0.95], [`${under}lower limb`, 'r', 1.4, 2], [`${under}lower trunk`, 'l', 0.9, 1.25], [`${under}upper trunk`, 'l', 0.6, 0.9],
    [`${under}upper limb`, 'l', 0.8, 1.05], [`${under}head and neck`, 'l', 0.3, 0.5],
  ] as const
  for (const [name, side, least, most] of known) {
    const { way } = to(name, side)
    assert.ok(end(way) > least && end(way) < most, `${name}: ${end(way)}`)
    way.forEach((s, i) => assert.ok(!i || s.metres - way[i - 1].metres < 0.035, `${name}: a gap at ${s.at}`))
  }
})

test('lymph from the right arm and the right of the head joins the blood on the right, all other on the left', () => {
  const first = (name: string, side: Side) => to(name, side).names[0]
  for (const n of ['Superficial lymphatic vessels of upper limb', 'Superficial lymphatic vessels of head and neck']) {
    assert.equal(first(n, 'r'), 'Right lymphatic duct', n)
    assert.equal(first(n, 'l'), 'Thoracic duct', n)
  }
  for (const side of ['l', 'r'] as const) assert.equal(first('Superficial lymphatic vessels of lower limb', side), 'Thoracic duct')
  assert.ok(inOrder(to('Superficial lymphatic vessels of lower limb', 'r').names, ['Thoracic duct', 'Cisterna chyli', 'Lumbar lymphatic trunk']))
})

test('what drains past a group of nodes is known', () => {
  const under = 'Superficial lymphatic vessels of '
  for (const [a, w] of [[atlas, ways], [her.atlas, herWays]] as const) for (const side of ['l', 'r'] as const) {
    const past = (name: string) => {
      const out = w.past(a.ids(a.named(name)!, side), [side])
      return (vessel: string) => Math.max(0, ...a.ids(a.named(vessel)!, side).map((i) => out.get(i) ?? 0))
    }
    const armpit = past('Axillary nodes')
    for (const n of ['upper limb', 'upper trunk']) assert.ok(armpit(under + n) > 0.95, `${n} ${side}: ${armpit(under + n)}`)
    for (const n of ['lower limb', 'lower trunk', 'head and neck']) assert.equal(armpit(under + n), 0, n)
    // From under the skin of the leg there is no way that leaves out the groin
    for (const group of ['Superficial inguinal nodes', 'External iliac nodes']) {
      const groin = past(group)
      for (const n of ['lower limb', 'lower trunk']) assert.ok(groin(under + n) > 0.99, `${n} ${side} past ${group}: ${groin(under + n)}`)
      for (const n of ['upper limb', 'upper trunk']) assert.equal(groin(under + n), 0, n)
    }
    assert.ok(past('Superficial popliteal nodes')('Posterior superficial lymphatic vessels of leg') > 0.99)
  }
})

test('nodes take in their own region and nothing from afar', () => {
  const list: [nodes: string, from: RegExp][] = [
    ...['II', 'III', 'IV', 'V'].map((k): [string, RegExp] => [`Neck level ${k} nodes`, /^(Scalp|Mouth)/]),
    ['Mediastinal lymph nodes', /^(Lung|Heart)/],
    ['Coeliac nodes', /^Stomach/],
    ['Superior mesenteric nodes', /^Bowel/],
    ['Inferior mesenteric nodes', /^Bowel/],
    ['Pancreatic nodes', /^Stomach/],
    ['Axillary nodes', /arm|chest|^Breast/],
    ['Superficial popliteal nodes', /calf|leg/],
    ['Prevertebral nodes', /chest|^Heart/],
  ]
  for (const [a, w] of [[atlas, ways], [her.atlas, herWays]] as const) for (const [nodes, from] of list) for (const side of ['l', 'r'] as const) {
    for (const x of drained(a, w, a.ids(a.named(nodes)!, side))?.areas ?? []) assert.match(x.name, from, nodes)
  }
})

test('a way through lymph nodes names them', () => {
  const foot = atlas.ids(atlas.named('Superficial lymphatic vessels of lower limb')!, 'r')[0]
  const nodes = ways.to(foot).flatMap((s) => s.nodes ?? []).map((i) => [atlas.raw(i).n, atlas.sideOf[i]] as const)
  // Those beside the great vessels are stored for both sides at once
  for (const n of [/superficial inguinal nodes$/, /external iliac nodes$/, /common iliac nodes$/, /caval nodes$/]) assert.ok(nodes.some(([name]) => n.test(name)), `${n}`)
  assert.ok(nodes.every(([, side]) => side !== 1), 'none of the left leg')
})

test('every lymph vessel and every group of nodes is described', () => {
  assert.ok(atlas.entities.filter((e) => !e.group && atlas.carries(e) === 'lymph').length >= 25)
  for (const e of [...atlas.entities, ...her.atlas.entities]) if (e.kind === 'Lymph') assert.ok(about(e.name)?.t, e.name)
})
