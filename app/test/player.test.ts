import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { Stage } from '../src/body/stage.ts'
import { Player } from '../src/move/player.ts'

/** A stage without a picture, that only notes the pose the body is in */
function stand() {
  const at = { hip: 0, knee: 0 }
  const tickers = new Set<(dt: number) => boolean>()
  const stage = {
    dofs: new Map([['hip.l', 0], ['knee.l', 1]]),
    tickers,
    arrive: () => () => {},
    wake() {},
    body: { muscles: () => [7], activate() {}, pose: (a: Float32Array) => void ([at.hip, at.knee] = a) },
  }
  const player = new Player(stage as unknown as Stage)
  return { at, player, stage, run: (dt: number) => tickers.forEach((f) => f(dt)) }
}

test('the camera is aimed at where the body will be, not at where it is in passing', () => {
  const { at, player, stage, run } = stand()
  player.hold('psoas', { 'hip.l': 90 }, [[7, 1]])
  let back = stage.arrive()
  assert.equal(at.hip, 90, 'on its way into a pose')
  back()
  assert.equal(at.hip, 0, 'and nothing has moved')
  run(1)
  assert.equal(at.hip, 90)

  // Another muscle is picked: the body comes to rest, and the camera leaves for the new one at once
  player.rest()
  assert.equal(at.hip, 90)
  back = stage.arrive()
  assert.equal(at.hip, 0, 'on its way to rest')
  back()
  assert.equal(at.hip, 90, 'and nothing has moved')
  run(0.2)
  assert.ok(at.hip > 0 && at.hip < 90)
  back = stage.arrive()
  assert.equal(at.hip, 0)
  back()
  assert.ok(at.hip > 0 && at.hip < 90)
  run(1)
  assert.equal(at.hip, 0)

  // The slider goes on under the finger: no easing, but the next picture is drawn a moment later
  player.hold('knee', { 'knee.l': 10 }, [])
  run(1)
  player.hold('knee', { 'knee.l': 60 }, [])
  back = stage.arrive()
  assert.equal(at.knee, 60)
  back()
  assert.equal(at.knee, 10)
})
