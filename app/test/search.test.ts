import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Search } from '../src/body/search.ts'
import { FAMOUS } from '../src/ui/ideas.ts'
import { about, atlas } from './data.ts'

const search = new Search(atlas, FAMOUS)
search.latin((e) => about[e.name]?.l)
const top = (q: string) => {
  const h = search.find(q)[0]
  return !h ? 'nothing' : h.type === 'entity' ? h.entity.title : h.movement.name
}

const EXPECT: Record<string, RegExp> = {
  levator: /^Levator scapulae$/, 'lev scap': /^Levator scapulae$/, 'levater scapula': /^Levator scapulae$/,
  collarbone: /^Clavicle$/, kneecap: /^Patella$/, 'shoulder blade': /^Scapula$/, 'thigh bone': /^Femur$/,
  traps: /^Trapezius$/, lats: /^Latissimus dorsi$/, quads: /Quadriceps|femoris|Vast/, acl: /^Anterior cruciate ligament$/,
  psoas: /^Psoas major$/, diafragm: /^Diaphragm$/, sciatic: /^Sciatic nerve$/, heart: /Heart/, 'musculus soleus': /^Soleus$/,
  abs: /^Rectus abdominis$/, calf: /^Gastrocnemius$/, liver: /^Liver$/, brain: /^Brain$/, 'vena cava': /vena cava/,
  squat: /^Squat$/, shrug: /^Shrug$/,
}

for (const [q, want] of Object.entries(EXPECT)) test(`"${q}" finds ${want.source}`, () => assert.match(top(q), want))

test('nonsense finds nothing', () => assert.equal(search.find('qzxvk').length, 0))

test('fast enough to run on every key', () => {
  const t = performance.now()
  for (const q of Object.keys(EXPECT)) search.find(q)
  assert.ok((performance.now() - t) / Object.keys(EXPECT).length < 40)
})
