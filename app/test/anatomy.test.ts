import assert from 'node:assert/strict'
import { statSync } from 'node:fs'
import { test } from 'node:test'
import { addressOf, HOME, SYSTEMS, systemsIn } from '../src/body/systems.ts'
import { inFat } from '../src/body/looks.ts'
import { MOVEMENTS } from '../src/move/library.ts'
import { roles } from '../src/move/roles.ts'
import { UNITS } from '../src/move/units.ts'
import { hasSignal } from '../src/flow/signal.ts'
import { IDEAS, PICKS, TRY, WAYS } from '../src/ui/ideas.ts'
import { about, atlas, content, her, man } from './data.ts'

test('every pack named in the index is there, at the size it states', () => {
  for (const s of man.systems) for (const l of s.levels) assert.equal(statSync(new URL(`../public/atlas/${l.file}`, import.meta.url)).size, l.bytes, l.file)
  assert.ok(statSync(new URL(`../public/atlas/${man.lines.file}`, import.meta.url)).size > 0)
})

test('every muscle has a body, both ends described, and a nerve route that exists', () => {
  assert.ok(content.muscles.length >= 180)
  for (const m of content.muscles) {
    assert.ok(m.p.length && m.p.every((i) => ['muscle', 'fascia'].includes(man.parts[i].s)), `${m.n}: geometry`)
    if (!m.o && !m.i) continue
    assert.ok(m.o && m.i && m.v && m.d, `${m.n}: origin, insertion, nerve and description`)
    if (m.r) assert.ok(content.routes[m.r[0]], `${m.n}: route ${m.r[0]}`)
  }
  for (const [k, r] of Object.entries(content.routes)) assert.ok(r.p.every((i) => man.parts[i]), `route ${k}`)
})

test('the fleshy part of every muscle is known, so its nerve does not end in a tendon', () => {
  for (const m of content.muscles) for (const i of m.p) {
    const { q, qg, n } = atlas.raw(i) as { q?: unknown[]; qg?: [number, number]; n: string }
    if (!q) continue
    assert.ok(qg && qg[0] >= 0 && qg[0] < qg[1] && qg[1] <= q.length - 1, `${n} ${qg}`)
  }
})

test('deep muscles lie under the ones that cover them', () => {
  const over = (n: string) => atlas.over(atlas.named(n)!).map((e) => e.title)
  assert.ok(over('Levator scapulae').includes('Trapezius'))
  assert.ok(over('Supraspinatus').includes('Trapezius'))
  assert.ok(over('Soleus').includes('Gastrocnemius'))
  const layer = (n: string) => Math.max(...atlas.named(n)!.left.map((i) => atlas.layer[i]))
  assert.ok(layer('Trapezius') < layer('Levator scapulae'))
  assert.ok(layer('Gluteus maximus') < layer('Piriformis'))
})

test('everything a movement names is in the atlas', () => {
  for (const m of MOVEMENTS) {
    for (const u of [...Object.keys(m.work), ...Object.keys(m.across ?? {}), ...(m.yield ?? []), ...Object.keys(m.timing ?? {})]) assert.ok(UNITS[u] || atlas.named(u)?.muscle, `${m.id}: ${u}`)
    for (const f of m.frame) assert.ok(man.parts.some((p) => p.n === f), `${m.id}: frame ${f}`)
  }
  for (const [u, parts] of Object.entries(UNITS)) for (const x of parts) assert.ok(man.parts.some((p) => p.n === x), `${u}: ${x}`)
})

test('suggestions lead somewhere', () => {
  for (const s of SYSTEMS) for (const [n] of IDEAS[s.key].list) {
    const on = [atlas, her.atlas].filter((a) => a.named(n))
    assert.ok(on.length, `${s.key}: ${n}`)
    for (const a of on) assert.ok(a.named(n)!.left.some((i) => HOME[a.system[i]] === s.key || (s.key === 'fat' && inFat(a, i))), `${n} belongs to ${s.key}`)
  }
  for (const n of TRY) assert.ok(atlas.named(n), n)
  for (const [n] of WAYS) assert.equal((atlas.named(n) ?? her.atlas.named(n))?.kind, 'Artery', n)
  for (const [n] of PICKS) assert.ok(hasSignal(atlas, atlas.named(n)!), n)
})

test('the fascia is one described sheet, and shares its tendons with the muscles', () => {
  const sheet = man.parts.filter((p) => p.s === 'fascia')
  assert.equal(new Set(sheet.map((p) => p.n)).size, sheet.length, 'each region once')
  for (const p of sheet) assert.ok(p.x !== undefined && about(p.n)?.t, p.n)
  for (const n of ['Iliotibial tract', 'Plantar aponeurosis', 'Epicranial aponeurosis']) {
    const e = atlas.named(n)!
    assert.deepEqual(new Set(atlas.ids(e, 'l').map((i) => atlas.system[i])), new Set(['muscle']), n)
    assert.deepEqual(new Set(atlas.ids(e, 'l', true).map((i) => atlas.system[i])), new Set(['fascia']), n)
    assert.equal(atlas.entities.filter((x) => x.name === n).length, 1, n)
  }
})

test('the main movers are known for well-known muscles', () => {
  const first = (n: string) => roles(n)[0]?.movement.id
  assert.equal(first('Levator scapulae'), 'shrug')
  assert.equal(first('Biceps brachii'), 'curl')
  for (const n of ['Psoas major', 'Subscapularis', 'Tibialis posterior', 'Diaphragm', 'Lateral pterygoid', 'Piriformis']) assert.ok(first(n), n)
})

test('every system has its own address', () => {
  for (const s of SYSTEMS) {
    assert.deepEqual(systemsIn(addressOf([s.key])), [s.key])
    assert.ok(!atlas.bySlug.has(addressOf([s.key])), `${s.name} is also the address of a structure`)
  }
  assert.deepEqual(systemsIn('skeleton-with-nerves'), ['bone', 'nerve'])
  assert.deepEqual(systemsIn('skeleton-with-nonsense'), [])
})

test('addresses are unique, titles are clean', () => {
  // Some hosts pass on only plain names, and keep a few for themselves. What starts with `female-` is on her.
  const taken = /^(settings|sidebar|customize|upgrade|downloads|comment-.*|(fe)?male)$/, own = (a: string) => !her.atlas.bySlug.has(/^female-(.+)$/.exec(a)?.[1] ?? '')
  for (const { entities } of [atlas, her.atlas]) {
    for (const a of [...entities.map((e) => e.slug), ...MOVEMENTS.map((m) => `move-${m.id}`)]) assert.ok(/^[a-z0-9-]+$/.test(a) && !taken.test(a) && own(a), a)
    assert.equal(new Set(entities.map((e) => e.slug)).size, entities.length)
    for (const e of entities) assert.ok(!/[_*;<>]| {2}|\.$/.test(e.title), e.title)
    assert.ok(entities.filter((e) => about(e.name)?.l).length > 1500)
  }
})
