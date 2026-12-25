// The command-line tool, and that what its guide teaches is true.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { test } from 'node:test'
import { read } from '../src/case/format.ts'
import { Names } from '../src/case/names.ts'
import { resolve } from '../src/case/resolve.ts'
import { guide, names as listed, skill } from '../tool/guide.ts'
import { hintFor } from '../tool/hints.ts'
import { atlas, bodies, her } from './data.ts'

const names = new Names(atlas)
/** On either body */
const known = (n: string) => names.find(n).length + her.names.find(n).length > 0
const run = (args: string[], input = '') => {
  const { status, stdout, stderr } = spawnSync(process.execPath, [join(import.meta.dirname, '../tool/cli.ts'), ...args], { input, encoding: 'utf8' })
  return { status, out: stdout, err: stderr }
}
const caseIn = async (out: string) => (await read(out.slice(out.indexOf('#') + 1).split(/\s/)[0]))!

test('every name in the guide is a name in the body', () => {
  const text = guide('link', bodies), table = text.slice(text.indexOf('## What common operations'), text.indexOf('Not in this body'))
  const said = [...table.matchAll(/`([^`]+)`/g)].map((m) => m[1])
  assert.ok(said.length > 70)
  for (const n of said) if (n !== 'human-body') assert.ok(known(n.split(', ')[0]), n)
  for (const line of listed(bodies).split('\n')) for (const n of line.slice(line.indexOf(':') + 1).split(', ')) {
    const clean = n.trim().replace(/^discs such as |^nerve roots such as /, '')
    for (const x of clean.split(/ to | and /)) assert.ok(known(x), `${x} in "${line.slice(0, 40)}"`)
  }
})

test('the links in the guide open as they stand', async () => {
  const links = [...guide('link', bodies).matchAll(/#(case\?title=Left\S+)/g)]
  assert.equal(links.length, 1)
  const got = await read(links[0][1])
  assert.deepEqual(got?.problems, [])
  assert.equal(got!.value.body, 'female')
  const { items, snags } = resolve(got!.value, her.names, her.atlas)
  assert.deepEqual(snags, [])
  assert.deepEqual(items.map((i) => i.state), ['affected', 'removed', 'removed', 'risk', 'risk'])
  assert.equal(items[0].size, 2.3)
})

test('the instructions for assistants keep to the form that they read', () => {
  const s = skill(bodies)
  const [, head] = /^---\n([^]*?)\n---\n/.exec(s) ?? []
  assert.match(head, /^name: human-body\ndescription: /)
  const about = head.split('\n')[1].slice('description: '.length)
  assert.ok(about.length < 1024 && !about.includes(': ') && !about.includes(' #'), 'plain YAML text')
  assert.ok(!/\{\{|\}\}|\{(SITE|TGZ|NAMES|LISTS)\}/.test(s + guide('link', bodies, 'x')))
})

test('show makes a link that holds the case', async () => {
  const c = { title: 'Mum’s hip (right)', when: 'done', note: 'She fell. 50% better & walking: slowly.', items: [{ part: 'Femoral head', side: 'right', state: 'removed', note: 'Broken; now metal, 32 mm.' }, { part: 'Acetabulum', side: 'right', state: 'repaired', label: 'New socket' }] }
  const { status, out } = run(['show'], '```json\n' + JSON.stringify(c, null, 1) + '\n```')
  assert.equal(status, 0)
  assert.match(out.split('\n')[0], /^https:\/\/\S+#case\?\S+$/)
  assert.deepEqual((await caseIn(out)).value, c)
  assert.match(out, /Was removed\s+Femoral head, right/)
  // What the plain form cannot say goes into the packed one
  const odd = run(['show'], JSON.stringify({ items: [{ part: 'liver', state: 'affected', label: 'a=b: c' }] }))
  assert.match(odd.out, /#case=/)
  assert.equal((await caseIn(odd.out)).value.items[0].label, 'a=b: c')
  assert.equal(JSON.parse(run(['read', odd.out.split('\n')[0]]).out).items[0].part, 'liver')
  assert.equal(JSON.parse(run(['read', '#case?affected=liver,+14+mm']).out).items[0].size, '1.4 cm')
})

test('show takes items one by one and tells what drains', () => {
  const { status, out } = run(['show', '--title', 'Armpit', '--removed', 'left axillary level I nodes', '--removed', 'axillary level II nodes, left', '--risk', 'left long thoracic nerve: Moves the shoulder blade', '--site', 'https://example.org/body/'])
  assert.equal(status, 0)
  assert.match(out, /^https:\/\/example\.org\/body\/#case\?title=Armpit&when=planned&removed=/)
  assert.match(out, /Skin of the arm and hand: all of it/)
})

test('the side of a nerve root counts, and shows', () => {
  assert.match(run(['show', '--affected', 'L5 nerve root']).err, /"L5 nerve root" exists on the left and on the right/)
  assert.match(run(['show', '--affected', 'L5 nerve root, right']).out, /Affected\s+L5 nerve root, right/)
  assert.match(run(['show', '--affected', 'right L5 nerve root']).out, /Affected\s+L5 nerve root, right/)
  assert.match(run(['show', '--affected', 'L5 nerve root, both']).out, /Affected\s+L5 nerve root, both sides/)
  assert.match(run(['find', 'spinal cord', 'left L5 nerve root']).out, /"spinal cord": Spinal cord\n"left L5 nerve root": L5 nerve root \(a place on Cauda equina\), left/)
  assert.match(run(['info', 'right L5 nerve root']).out, /^L5 nerve root: a place on this structure:\nCauda equina[^]*Vessels close to that place on the right/)
})

test('show tells what is gone afterwards, and what is named twice', () => {
  const { out } = run(['show', '--removed', 'breast, left, upper outer, 18 mm', '--removed', 'axillary level I nodes, left', '--landmark', 'axillary level I nodes, left', '--removed', 'right kidney, upper'])
  assert.match(out, /Gone in the view "Afterwards":\n  The finding of 1\.8 cm\. Breast, upper outer, left: the rest of it stays\n  Axillary level I nodes, left\n  Kidney, upper, right, but not the rest of the kidney\n/)
  // A lump goes with the organ that it lies in, even if the report only names the organ as a whole, and stays in one that stays
  const lump = (...rest: string[]) => run(['show', '--affected', 'Lump = left lobe of thyroid gland, 2.3 cm', ...rest]).out
  assert.match(lump('--removed', 'left lobe of thyroid gland'), /Afterwards":\n  Left lobe of thyroid gland\n  Lump, along with it\n/)
  assert.match(lump('--removed', 'thyroid gland'), /Lump, along with it\n/)
  assert.doesNotMatch(lump('--removed', 'right lobe of thyroid gland'), /along with it/)
  assert.match(run(['show', '--affected', 'Tumour = breast, left, upper outer, 12 mm', '--removed', 'breast, left, upper outer, 3 cm']).out, /Tumour, along with it/)
  assert.match(out, /Named twice:\n  Axillary level I nodes, left is there as "removed" and as "landmark"/)
  assert.match(out, /Skin of the chest and upper back: all of it\n  Breast: most of it/)
})

test('there is no link for names that are not known, unless asked for', () => {
  const items = ['--affected', 'warp core', '--affected', 'left kidney']
  const no = run(['show', ...items])
  assert.equal(no.status, 1)
  assert.equal(no.out, '')
  assert.match(no.err, /"warp core"/)
  assert.equal(run(['show', ...items, '--anyway']).status, 0)
  assert.match(run(['show', '--affected', 'kidney']).err, /left and on the right/)
  assert.equal(run(['show'], '{').status, 2)
  assert.equal(run(['fly']).status, 2)
})

test('find and info answer in words', () => {
  const { status, out } = run(['find', 'gallbladder', 'meniscus', 'sentinel node'])
  assert.equal(status, 0)
  assert.match(out, /"gallbladder": Gallbladder/)
  assert.match(out, /Medial meniscus/)
  assert.ok(out.includes(hintFor('sentinel node')!))
  assert.match(run(['info', 'left axillary level II nodes']).out, /Axillary vein/)
  assert.match(run(['list', 'lymph']).out, /Axillary level I nodes \[left, right\]/)
})
