import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { Director } from '../src/director.ts'
import { atlas } from './data.ts'

// What the start page leaves for the app
Object.assign(globalThis, { window: { __early: { body: 'male' } } })
const { attach, select } = await import('../src/actions.ts')
const { get, set } = await import('../src/store.ts')
attach({ stage: { atlas }, focus() {} } as unknown as Director)

test('picking a structure in the picture leaves the layers and the view as they are', () => {
  for (const e of atlas.entities) for (const [shown, peel] of [[['muscle'], 2], [['muscle'], 4], [['bone'], 0], [['fat'], 0], [['organ', 'nerve'], 0]] as const) for (const fly of [false, true]) {
    set({ mode: 'explore', selected: null, around: 'solid', shown: [...shown], peel })
    select(e, { there: true, fly })
    assert.deepEqual([get().selected, get().shown, get().peel], [e.index, shown, peel], `${e.title}, ${shown}, ${peel} off`)
    if (!fly) assert.equal(get().around, 'solid', e.title)
  }
})

test('search leaves the layers off, and opens all of them only when it brings the muscles', () => {
  for (const n of ['Longissimus', 'Iliocostalis', 'Biceps brachii']) {
    const e = atlas.named(n)!
    set({ mode: 'explore', selected: null, shown: ['muscle'], peel: 2 })
    select(e)
    assert.deepEqual([get().shown, get().peel], [['muscle'], 2], n)
    set({ mode: 'explore', selected: null, shown: ['nerve'], peel: 2 })
    select(e)
    assert.deepEqual([get().shown, get().peel], [['muscle'], 0], n)
  }
})
