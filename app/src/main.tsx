import '@fontsource-variable/schibsted-grotesk/wght.css'
import '@fontsource-variable/newsreader/wght-italic.css'
import './ui/app.css'
import { createRoot } from 'react-dom/client'
import { attach, openMode, openMovement, select, sendSignal, focusVessel, showSystem } from './actions.ts'
import { guessTier, NoGraphics, Stage } from './body/stage.ts'
import { addressOf, systemsIn } from './body/systems.ts'
import { Director } from './director.ts'
import { hasSignal } from './flow/signal.ts'
import { MOVEMENTS } from './move/library.ts'
import { get, set, watch } from './store.ts'
import { bringTexts } from './texts.ts'
import { App } from './ui/app.tsx'

createRoot(document.getElementById('root')!).render(<App />)

async function boot() {
  const tier = guessTier()
  const stage = await Stage.open(document.getElementById('stage') as HTMLCanvasElement, tier)
  const director = new Director(stage)
  director.auto = tier
  attach(director)
  // Lets tests and the console reach the renderer
  Object.assign(window, { __stage: stage, __director: director })
  if (get().quality !== 'auto') stage.setTier(get().quality === 'fine' ? 2 : 0)
  set({ loaded: 0.05 })
  await director.open((share) => set({ loaded: Math.max(get().loaded, 0.05 + share * 0.9) }))
  bringTexts().catch(() => {})
  followAddress(director)
}

/** The address names what is on screen, so a view can be shared or returned to */
function followAddress(d: Director) {
  const { atlas } = d.stage
  const go = () => {
    const h = decodeURIComponent(location.hash.slice(1))
    if (!h) return
    const [, mode, rest] = /^(move|blood|signals)(?:-(.+))?$/.exec(h) ?? []
    const e = atlas.bySlug.get(rest ?? h)
    if (mode === 'move') return MOVEMENTS.some((m) => m.id === rest) ? openMovement(rest) : openMode('move')
    if (mode === 'blood') return e?.kind === 'Artery' || e?.kind === 'Vein' ? focusVessel(e) : openMode('blood')
    if (mode === 'signals') return e && hasSignal(atlas, e) ? sendSignal(e) : openMode('signals')
    if (e) return select(e)
    systemsIn(h).forEach((k, i) => showSystem(k, i > 0))
  }
  go()
  let mine = location.hash
  addEventListener('hashchange', () => location.hash !== mine && go())
  watch((s) => {
    const slug = (i: number | null) => (i === null ? '' : `-${atlas.entities[i].slug}`)
    const system = s.shown.length === 1 && s.shown[0] === 'muscle' ? '' : addressOf(s.shown)
    const h = s.mode === 'move' ? `move-${s.movement}` : s.mode === 'blood' ? `blood${slug(s.vessel)}` : s.mode === 'signals' ? `signals${slug(s.target)}` : slug(s.selected).slice(1) || system
    if (`#${h}` === mine || (!h && !mine)) return
    mine = h ? `#${h}` : ''
    try {
      history.replaceState(null, '', mine || location.pathname + location.search)
    } catch { /* not allowed in some frames */ }
  })
}

boot().catch((e: unknown) => {
  console.error(e)
  set({
    failed: e instanceof NoGraphics
      ? 'This browser has no working WebGPU or WebGL 2. Update it, or turn on hardware acceleration in its settings.'
      : 'Part of the model did not arrive. Check the connection and try again.',
  })
})
