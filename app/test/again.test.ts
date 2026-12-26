import assert from 'node:assert/strict'
import { test } from 'node:test'
import { bring, isMissing, missing, patiently } from '../src/again.ts'

test('a hitch in the network is waited out', async () => {
  const rounds: number[] = []
  const got = await patiently(async (k) => {
    rounds.push(k)
    if (k < 2) throw new TypeError('Load failed')
    return 'here'
  }, 4, 1)
  assert.equal(got, 'here')
  assert.deepEqual(rounds, [0, 1, 2])
})

test('what keeps failing says why in the end', async () => {
  let n = 0
  await assert.rejects(patiently(async () => {
    n++
    throw new Error('Could not load x (503)')
  }, 3, 1), /503/)
  assert.equal(n, 3)
})

test('a file that is gone is not asked for again', async () => {
  let n = 0
  await assert.rejects(patiently(async () => {
    n++
    throw missing('atlas/joint.bin')
  }, 4, 1), isMissing)
  assert.equal(n, 1)
})

test('a missing file is still known as one after a worker has passed the news on', () => {
  assert.ok(isMissing(new Error(String(missing('atlas/joint.bin')))))
  assert.ok(!isMissing(new Error('Could not load atlas/joint.bin (500)')))
})

test('a panel that did not arrive never breaks what waits for it', async () => {
  let n = 0
  assert.equal(await bring(async () => {
    if (++n < 2) throw new TypeError('Importing a module script failed.')
    return 'panel'
  }), 'panel')
})
