import '@fontsource-variable/schibsted-grotesk/wght.css'
import '@fontsource-variable/newsreader/wght-italic.css'
import './ui/app.css'
import { createRoot } from 'react-dom/client'
import { bring, isMissing, pause, renew } from './again.ts'
import { attach, openMode, openMovement, select, sendSignal, focusVessel, showBody, showSystem } from './actions.ts'
import type { Sex } from './body/atlas.ts'
import { guessTier, NoGraphics, Stage } from './body/stage.ts'
import { addressOf, systemsIn } from './body/systems.ts'
import { Director } from './director.ts'
import { hasSignal } from './flow/signal.ts'
import { MOVEMENTS } from './move/library.ts'
import { early } from './start.ts'
import { get, set, watch } from './store.ts'
import { bringTexts } from './texts.ts'
import { App } from './ui/app.tsx'

early.mark('app', 1)
void early.styled.then(() => createRoot(document.getElementById('root')!).render(<App />))

let following = false, used = false

/** Start the picture. After the graphics chip has stopped it can take a phone some seconds to get it going again. */
async function start(view?: Float32Array) {
  for (let k = 1; ; k++) {
    try {
      return await boot(view)
    } catch (e) {
      if (isMissing(e) || k >= (e instanceof NoGraphics && losses.length ? 5 : 2)) throw e
      console.error(e)
      await pause(400 * 2 ** k)
      await inFront()
      early.again(gpuOf(k > 2))
    }
  }
}

/** A page in the background may not get the chip until it is in front again */
async function inFront() {
  while (document.hidden) await new Promise((r) => document.addEventListener('visibilitychange', r, { once: true }))
}
let front = 0
document.addEventListener('visibilitychange', () => (front = performance.now()))

/** The renderer to start with: WebGPU where there is one, or the plainer one */
const gpuOf = (plain: boolean) => (plain || !('gpu' in navigator) || new URLSearchParams(location.search).has('gl') ? 'webgl' : 'webgpu')

/** `view`: where the camera was, when this takes over from a picture that was lost */
async function boot(view?: Float32Array) {
  const tier = guessTier()
  let canvas = document.getElementById('stage') as HTMLCanvasElement
  if (used) {
    // A canvas cannot be used again once its context is gone
    const fresh = canvas.cloneNode() as HTMLCanvasElement
    canvas.replaceWith(fresh)
    canvas = fresh
  }
  used = true
  const stage = await Stage.open(canvas, tier, get().body, strain)
  const director = new Director(stage)
  director.auto = tier
  stage.lost = () => void revive(director).catch(fail)
  attach(director)
  // Lets tests and the console reach the renderer
  Object.assign(window, { __stage: stage, __director: director })
  if (get().quality !== 'auto') stage.setTier(get().quality === 'fine' ? 2 : 0)
  try {
    await director.open(view)
  } catch (e) {
    // Then `revive` has taken over
    if (stage.gone) return
    attach(null)
    director.close()
    throw e
  }
  if (stage.gone || following) return
  following = true
  bringTexts().catch(() => {})
  followAddress(director)
}

const losses: number[] = []
/** How often that was because the picture asked too much, and not because the page had been in the background */
let strain = 0
/** The graphics chip let go of the picture: draw it again, with everything as it was */
async function revive(old: Director) {
  const now = performance.now()
  losses.push(now)
  const lately = losses.filter((t) => now - t < 60_000).length
  if (!document.hidden && now - front > 4000) strain++
  const view = old.stage.view()
  attach(null)
  set({ loaded: 0, hover: null })
  await new Promise((r) => setTimeout(r))
  old.close()
  await inFront()
  if (lately > 4) throw new NoGraphics('The graphics chip keeps stopping')
  // Do without WebGPU if it was the one to give up twice
  early.again(lately > 1 || old.stage.gpu === 'webgl' ? 'webgl' : old.stage.gpu)
  await start(view)
}

/** The address names what is on screen, so a view can be shared or returned to */
function followAddress(d: Director) {
  const { stage } = d
  /** a report is on its way: its address stays until it is there */
  let held = false
  const go = () => {
    const { hash } = location
    if (/^#case[=?]/.test(hash)) {
      held = true
      return void bring(() => import('./case/open.ts')).then((m) => m.openReport(hash)).catch(() => {}).finally(() => (held = false))
    }
    let h = ''
    try {
      h = decodeURIComponent(location.hash.slice(1))
    } catch { /* cut off in the middle of a character */ }
    const her = /^female(?:-(.*))?$/.exec(h)
    // Some names begin with that word themselves
    if (!her || stage.atlasOf('female').bySlug.has(h)) return see(h)
    // Nobody else's link changes which body a person finds here next time
    void showBody('female').then((there) => there && see(her[1] ?? ''))
  }
  const see = (h: string) => {
    if (!h) return
    const [, mode, rest] = /^(move|blood|signals)(?:-(.+))?$/.exec(h) ?? []
    // What only the other body has brings that body
    const atlas = [stage.atlas.sex, 'male', 'female'].map((x) => stage.atlasOf(x as Sex)).find((a) => a.bySlug.has(rest ?? h)) ?? stage.atlas
    const e = atlas.bySlug.get(rest ?? h)
    if (mode === 'move') return MOVEMENTS.some((m) => m.id === rest) ? openMovement(rest) : openMode('move')
    if (mode === 'blood') return e && atlas.carries(e) ? focusVessel(e) : openMode('blood')
    if (mode === 'signals') return e && hasSignal(atlas, e) ? sendSignal(e) : openMode('signals')
    if (e) return select(e)
    systemsIn(h).forEach((k, i) => showSystem(k, i > 0))
  }
  go()
  let mine = location.hash
  addEventListener('hashchange', () => location.hash !== mine && go())
  watch((s) => {
    if (held && !s.report) return
    const slug = (i: number | null) => (i === null ? '' : `-${stage.atlas.entities[i].slug}`)
    const system = s.shown.length === 1 && s.shown[0] === 'muscle' ? '' : addressOf(s.shown)
    const view = s.mode === 'move' ? `move-${s.movement}` : s.mode === 'blood' ? `blood${slug(s.vessel)}` : s.mode === 'signals' ? `signals${slug(s.target)}` : slug(s.selected).slice(1) || system
    const h = s.report && s.mode === 'explore' ? s.report.link : [s.body === 'female' && 'female', view].filter(Boolean).join('-')
    if (`#${h}` === mine || (!h && !mine)) return
    mine = h ? `#${h}` : ''
    try {
      history.replaceState(null, '', mine || location.pathname + location.search)
      mine = location.hash
    } catch { /* not allowed in some frames */ }
  })
}

function fail(e: unknown) {
  console.error(e)
  // Most likely an update has replaced what this page asks for
  if (!(e instanceof NoGraphics) && navigator.onLine && renew()) return
  early.stop()
  set({
    failed: e instanceof NoGraphics
      ? losses.length ? 'The graphics chip stopped and would not start again. Close other heavy tabs, then try again.' : 'This browser has no working WebGPU or WebGL 2. Update it, or turn on hardware acceleration in its settings.'
      : 'Part of the model did not arrive. Check the connection and try again.',
  })
}
start().catch(fail)
