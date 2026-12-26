// The command-line tool, and that what its guide teaches is true.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { test } from 'node:test'
import { read } from '../src/case/format.ts'
import { Names } from '../src/case/names.ts'
import { resolve, seats } from '../src/case/resolve.ts'
import { abilities, call } from '../tool/abilities.ts'
import { serve } from '../tool/connect.ts'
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
  assert.ok(!/\{\{|\}\}|\{(SITE|TGZ|NAMES|LISTS)\}/.test(s + guide('link', bodies, 'x') + guide('agent', bodies)))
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
  assert.match(lump('--removed', 'left lobe of thyroid gland'), /Afterwards":\n  Left lobe of thyroid gland\n  Lump, along with the left lobe of thyroid gland\n/)
  assert.match(lump('--removed', 'thyroid gland'), /Lump, along with the thyroid gland\n/)
  assert.doesNotMatch(lump('--removed', 'right lobe of thyroid gland'), /along with/)
  assert.match(run(['show', '--affected', 'Tumour = breast, left, upper outer, 12 mm', '--removed', 'breast, left, upper outer, 3 cm']).out, /Tumour, along with what is cut out there/)
  assert.match(out, /Named twice:\n  Axillary level I nodes, left is there as "removed" and as "landmark"/)
  assert.match(out, /Skin of the chest and upper back: all of it\n  Breast: most of it/)
})

test('sizes, distances and places are told apart', () => {
  const { status, out } = run(['show', '--affected', "Tumour = right breast, 10 o'clock 5 cm from the nipple, 2.4 cm", '--affected', "Cyst = left breast at 3 o'clock, 6 mm"])
  assert.equal(status, 0)
  assert.match(out, /Tumour: Breast, 10 o'clock 5 cm from the nipple, right, 2\.4 cm/)
  assert.match(out, /Cyst: Breast, 3 o'clock, left, 6 mm/)
  assert.match(run(['show', '--affected', 'left breast, upper outer, 2.4 cm, 4 cm from the skin edge']).err, /"4 cm from the skin edge" is a distance and not a size/)
  assert.match(run(['show', '--affected', 'left breast, upper outer, 2.4 cm, 1.1 cm']).err, /more than one size: "2\.4 cm" and "1\.1 cm"/)
  assert.match(run(['show', '--affected', "left kidney, 10 o'clock"]).err, /"10 o'clock" is not a place on "Kidney": only a breast is read like a clock/)
})

test('the hours of a breast run as on a clock that is seen from in front', () => {
  const at = (part: string) => {
    const { items, snags } = resolve({ title: '', when: 'now', items: [{ part, size: 0.6, state: 'affected' }] }, her.names, her.atlas)
    assert.deepEqual(snags, [], part)
    return seats(her.atlas, items[0]).map((s) => s.at)[0]
  }
  const [left, right] = ['left', 'right'].map((s) => [12, 3, 6, 9].map((h) => at(`${s} breast, ${h} o'clock`)))
  // 3 is on the left of the person: outer on the left breast, inner on the right one
  assert.ok(left[1][0] > left[3][0] && left[3][0] > 0 && right[1][0] > right[3][0] && right[1][0] < 0)
  assert.ok(left[0][1] > left[2][1] && right[0][1] > right[2][1])
  const far = (cm: number) => at(`left breast, 3 o'clock ${cm} cm from the nipple`)[0]
  assert.ok(Math.abs(far(4) - far(2) - 0.02) < 0.004, `${far(4)} ${far(2)}`)
})

test('the time is read in plain words, and nothing is lost unseen', async () => {
  const when = async (w: string) => (await caseIn(run(['show', '--when', w, '--removed', 'gallbladder']).out)).value.when
  assert.deepEqual([await when('last week'), await when('in two weeks'), await when('two years ago'), await when('currently')], ['done', 'planned', 'done', 'now'])
  assert.match(run(['show', '--when', 'maybe', '--removed', 'gallbladder']).err, /"when" is "maybe"/)
  assert.match(run(['show', '--removed', 'gallbladder']).out, /nothing says when. If it is over, add --when done/)
  assert.doesNotMatch(run(['show', '--when', 'planned', '--removed', 'gallbladder']).out, /nothing says when/)
  const { status, err } = run(['show'], JSON.stringify({ title: 'x', notes: 'a', items: [{ part: 'gallbladder', state: 'removed', comment: 'b' }] }))
  assert.equal(status, 1)
  assert.match(err, /"gallbladder": "comment" is not known and would be lost/)
  assert.match(err, /"notes" is not known and would be lost/)
})

test('what lies close is measured, not guessed from boxes', () => {
  const near = (name: string, body: string) => run(['info', name, '--body', body]).out
  const uterus = near('uterus', 'female')
  for (const n of ['Uterine artery', 'Uterine tube', 'Vagina', 'Urinary bladder']) assert.ok(uterus.includes(n), n)
  assert.doesNotMatch(near('right axillary level I nodes', 'female'), /pulmonary|lobar/i)
  assert.match(near('right axillary level I nodes', 'female'), /Nerves close to it on the right, on the female body:.*Long thoracic nerve/)
  assert.match(near('prostate', 'male'), /Organs close to it, on the male body:.*Urinary bladder.*Rectum/)
})

test('a finding is not taken for a structure', () => {
  const { err, out } = run(['find', 'meniscal tear', 'endometrioma of the left ovary', 'zygoma', 'uterine vessels'])
  const all = err + out
  assert.match(all, /"meniscal tear": a finding, and not a structure[^\n]*"Tear = <structure>"[^\n]*"Medial meniscus"/)
  assert.match(all, /"Endometrioma = <structure>"\. That may be "Ovary"/)
  assert.match(all, /"zygoma": Zygomatic bone/)
  assert.match(all, /"uterine vessels": Uterine artery[^\n]*\n"uterine vessels": Uterine veins/)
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

// ---- The connection for other agents ----

const NEW = '2026-07-28', META = { 'io.modelcontextprotocol/protocolVersion': NEW, 'io.modelcontextprotocol/clientCapabilities': {} }
const ask = (id: number, method: string, params: object = {}) => ({ jsonrpc: '2.0', id, method, params })
const CASE = { title: 'Gallbladder', when: 'planned', items: [{ part: 'gallbladder', state: 'removed' }, { part: 'bile duct', state: 'risk' }] }

test('agents connect over a pipe, with and without the handshake of old', async () => {
  const p = spawn(process.execPath, [join(import.meta.dirname, '../tool/cli.ts'), 'mcp'], { stdio: ['pipe', 'pipe', 'inherit'] })
  const lines = [
    ask(1, 'initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 't', version: '1' } }), { jsonrpc: '2.0', method: 'notifications/initialized' },
    ask(2, 'tools/list'), ask(3, 'tools/call', { name: 'show_report', arguments: CASE }), ask(4, 'nothing/here'),
    ask(5, 'server/discover', { _meta: META }), ask(6, 'tools/call', { name: 'find_names', arguments: { names: 'gallbladder' }, _meta: META }), ask(7, 'tools/list', { _meta: { ...META, 'io.modelcontextprotocol/protocolVersion': '1900-01-01' } }),
    ask(8, 'initialize', { protocolVersion: '1999-01-01' }), ask(9, 'tools/call', { name: 'nothing' }),
  ]
  p.stdin.end(lines.map((l) => JSON.stringify(l)).join('\n') + '\nnot json\n')
  let text = ''
  for await (const c of p.stdout) text += c
  // Nothing but answers on that pipe, one to a line
  const got = new Map(text.trim().split('\n').map((l) => JSON.parse(l)).map((r) => [r.id, r]))
  assert.equal(got.size, 10)
  assert.equal(got.get(1).result.protocolVersion, '2025-06-18')
  assert.equal(got.get(1).result.serverInfo.name, 'human-body')
  assert.equal(got.get(2).result.tools.length, 6)
  assert.equal(got.get(2).result.resultType, undefined)
  assert.match(got.get(3).result.content[0].text, /^https:\/\/\S+#case\?title=Gallbladder&when=planned&removed=gallbladder&risk=bile\+duct\n/)
  assert.equal(got.get(4).error.code, -32601)
  assert.ok(got.get(5).result.supportedVersions.includes(NEW) && got.get(5).result.ttlMs > 0 && got.get(5).result.capabilities.tools)
  assert.equal(got.get(6).result.resultType, 'complete')
  assert.equal(got.get(6).result.content[0].text, '"gallbladder": Gallbladder')
  assert.equal(got.get(7).error.code, -32022)
  assert.equal(got.get(8).result.protocolVersion, '2025-11-25')
  assert.equal(got.get(9).error.code, -32602)
  assert.equal(got.get(null).error.code, -32700)
})

test('agents connect at an address, and nobody else does', async () => {
  const open = await serve(abilities(true), '1', { host: '127.0.0.1', port: 0, origins: ['https://tools.example'] }), locked = await serve(abilities(false), '1', { host: '127.0.0.1', port: 0, origins: [], token: 'secret' })
  const post = async (path: string, body: unknown, headers: Record<string, string> = {}, port = open.port) => {
    const res = await fetch(`http://127.0.0.1:${port}${path}`, { method: 'POST', headers: { 'content-type': 'application/json', ...headers }, body: JSON.stringify(body) })
    const text = await res.text()
    return { status: res.status, body: text ? JSON.parse(text) : null, head: res.headers }
  }
  try {
    const list = ask(1, 'tools/list'), now = ask(2, 'tools/call', { name: 'show_report', arguments: CASE, _meta: META })
    assert.equal((await post('/mcp', list)).body.result.tools.length, 6)
    assert.equal((await post('/mcp', { jsonrpc: '2.0', method: 'notifications/initialized' })).status, 202)
    const right = { 'mcp-protocol-version': NEW, 'mcp-method': 'tools/call', 'mcp-name': 'show_report' }
    assert.match((await post('/mcp', now, right)).body.result.content[0].text, /^https:/)
    for (const wrong of [{}, { ...right, 'mcp-name': 'read_guide' }, { ...right, 'mcp-protocol-version': '2025-11-25' }]) {
      const got = await post('/mcp', now, wrong)
      assert.deepEqual([got.status, got.body.error.code], [400, -32020])
    }
    // Pages from elsewhere are turned away, those on this computer and invited ones are not
    for (const [origin, status] of [['https://evil.example', 403], ['null', 403], ['http://localhost.evil.example', 403], ['http://localhost:3000', 200], ['https://tools.example', 200]] as const) assert.equal((await post('/mcp', list, { origin })).status, status, origin)
    assert.equal((await post('/mcp', list, {}, locked.port)).status, 401)
    assert.equal((await post('/mcp', list, { authorization: 'Bearer secret' }, locked.port)).status, 200)
    // Without the protocol
    const plain = await post('/tools/show_report', { ...CASE, items: JSON.stringify(CASE.items) })
    assert.ok(plain.body.ok && plain.body.text.startsWith('https:'))
    const api = await (await fetch(`http://127.0.0.1:${open.port}/openapi.json`)).json() as { paths: object }
    assert.deepEqual(Object.keys(api.paths), abilities(true).map((a) => `/tools/${a.name}`))
  } finally {
    open.close()
    locked.close()
  }
})

test('short names that are not known lead to the right ones', () => {
  const said = (n: string) => run(['find', n]).out.trim(), offers = (n: string) => [...(/Do you mean ([^?]*)\?/.exec(said(n))?.[1] ?? '').matchAll(/"([^"]+)"/g)].map((m) => m[1])
  // Which region a level is in is for the report to say
  for (const n of ['level III nodes', 'left level III lymph nodes']) assert.deepEqual(offers(n), ['Axillary level III nodes', 'Neck level III nodes'], n)
  for (const level of ['Neck level II nodes', 'Neck level III nodes', 'Neck level IV nodes', 'Axillary level II nodes']) assert.ok(offers('levels II-IV').includes(level), level)
  assert.ok(offers('level 4 nodes').includes('Neck level IV nodes') && !offers('level 4 nodes').some((n) => /level (I|II|III|V|VI) /.test(n)))
  assert.deepEqual(offers('level 7 nodes'), ['Inferior tracheobronchial nodes'])
  assert.deepEqual(offers('L4 level'), ['Vertebra L4'])
  assert.match(said('left lateral neck dissection'), /levels II to V/)
  // Letters stand for the beginnings of words, and are never looked for within them
  assert.deepEqual(offers('ICA'), ['Internal carotid artery'])
  assert.deepEqual(offers('left FCU'), ['Flexor carpi ulnaris'])
  assert.ok(offers('CCA').includes('Left common carotid artery') && !offers('CCA').includes('Gastrocnemius'))
  assert.ok(offers('PV').includes('Hepatic portal vein') && offers('PV').includes('Pulmonary veins'))
  assert.match(said('GTPS'), /^"GTPS": not known by these letters\. Give the name in full\.$/)
  assert.ok(offers('HEEL').includes('Calcaneus'))
})

test('what small models get wrong is understood or explained', async () => {
  const all = abilities(false), say = async (name: string, args: unknown) => (await call(all, name, args))!
  const short = await say('show_report', { title: 'x', items: [{ part: 'left kidney, upper, 2 cm', state: 'removed', note: 'A cyst.' }] })
  assert.match(short.text, /removed=left\+kidney,\+upper,\+2\+cm:\+A\+cyst/)
  assert.match((await say('show_report', { title: 'x', items: [{ part: 'kidney', state: 'removed' }] })).text, /no link yet[^]*left and on the right/)
  assert.match((await say('show_report', { title: 'x', body: 'dog', items: [{ part: 'liver', state: 'affected' }] })).text, /"body" is "dog"/)
  const forced = await say('show_report', { title: 'x', note: 'none', body: 'unknown', when: 'planned', items: [{ part: 'liver', state: 'affected', size: 'bulges to the left' }, { part: 'long thoracic nerve', side: 'right', at: 'right', size: 'none', label: 'N/A', state: 'risk', note: '' }] })
  assert.match(forced.text, /#case\?title=x&when=planned&affected=liver&risk=long\+thoracic\+nerve,\+right\n[^]*Check: nothing is marked as removed/)
  assert.match((await say('show_report', { title: 'x', items: [{ part: 'breast', side: 'right', state: 'affected', at: "10 o'clock", size: '4 cm from the nipple' }] })).text, /no link yet[^]*is a distance[^]*belongs into "at"/)
  assert.match((await say('show_report', { title: 'x', items: [{ part: 'axillary level I nodes', side: 'right', state: 'removed', at: 'right axillary region' }] })).text, /removed=axillary\+level\+I\+nodes,\+right/)
  assert.match((await say('show_report', { title: 'x', items: [{ part: 'stomach', state: 'removed', at: 'moon region' }] })).text, /^There is no link yet[^]*"moon region" is not a place on "Stomach"/)
  assert.match((await say('find_names', {})).text, /Give "names"/)
  assert.match((await say('find_names', '["liver"]')).text, /JSON object/)
  assert.match((await say('describe_structure', { name: 'levator scapulae' })).text, /See it: https:\/\/\S+#levator-scapulae$/)
  assert.equal(await call(all, 'delete_everything', {}), undefined)
  // Opening a browser is only for agents that work on the person's own computer
  assert.ok(!JSON.stringify(all).includes('"open"') && JSON.stringify(abilities(true)).includes('"open"'))
  assert.equal(JSON.parse(run(['tools']).out).length, 6)
  assert.match(run(['call', 'find_names', '{"names":["liver"]}']).out, /^"liver": Liver\n$/)
})
