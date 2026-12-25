import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { Side } from '../src/body/atlas.ts'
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
  for (const [name, side, least, most] of [['Dorsalis pedis artery', 'l', 1.4, 1.8], ['Radial artery', 'r', 0.7, 0.95], ['Superficial lymphatic vessels of lower limb', 'r', 1.4, 2]] as const) {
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
  const past = (name: string, side: Side) => {
    const out = ways.past(atlas.ids(atlas.named(name)!, side), [side])
    return (vessel: string) => Math.max(0, ...atlas.ids(atlas.named(vessel)!, side).map((i) => out.get(i) ?? 0))
  }
  const armpit = past('Axillary nodes', 'l')
  for (const n of ['Superficial lymphatic vessels of upper limb', 'Superficial lymphatic vessels of upper trunk']) assert.ok(armpit(n) > 0.9, n)
  for (const n of ['Superficial lymphatic vessels of lower limb', 'Superficial lymphatic vessels of head and neck']) assert.equal(armpit(n), 0, n)
  const groin = past('Superficial inguinal nodes', 'r')
  for (const n of ['Superficial lymphatic vessels of lower limb', 'Superficial lymphatic vessels of lower trunk']) assert.ok(groin(n) > 0.9, n)
  assert.equal(groin('Superficial lymphatic vessels of upper limb'), 0)
})

test('every lymph vessel and every group of nodes is described', () => {
  assert.ok(atlas.entities.filter((e) => !e.group && atlas.carries(e) === 'lymph').length >= 25)
  for (const e of [...atlas.entities, ...her.atlas.entities]) if (e.kind === 'Lymph') assert.ok(about(e.name)?.t, e.name)
})
