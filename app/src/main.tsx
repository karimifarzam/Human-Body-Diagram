import '@fontsource-variable/schibsted-grotesk/wght.css'
import '@fontsource-variable/newsreader/wght-italic.css'
import './ui/app.css'
import { createRoot } from 'react-dom/client'
import { attach, openMode, openMovement, select, sendSignal, focusVessel } from './actions.ts'
import { guessTier, Stage } from './body/stage.ts'
import { Director } from './director.ts'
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
    if (h === 'blood') return openMode('blood')
    if (h === 'signals') return openMode('signals')
    const [, mode, rest] = /^(move|blood|signals)-(.+)$/.exec(h) ?? []
    const e = atlas.bySlug.get(rest ?? h)
    if (mode === 'move') openMovement(rest)
    else if (mode === 'blood' && e) focusVessel(e)
    else if (mode === 'signals' && e) sendSignal(e)
    else if (e) select(e)
  }
  go()
  let mine = location.hash
  addEventListener('hashchange', () => location.hash !== mine && go())
  watch((s) => {
    const slug = (i: number | null) => (i === null ? '' : `-${atlas.entities[i].slug}`)
    const h = s.mode === 'move' ? `move-${s.movement}` : s.mode === 'blood' ? `blood${slug(s.vessel)}` : s.mode === 'signals' ? `signals${slug(s.target)}` : slug(s.selected).slice(1)
    if (`#${h}` === mine || (!h && !mine)) return
    mine = h ? `#${h}` : ''
    try {
      history.replaceState(null, '', mine || location.pathname + location.search)
    } catch { /* not allowed in some frames */ }
  })
}

boot().catch((e: unknown) => {
  console.error(e)
  const offline = String(e).includes('load')
  set({ failed: offline ? 'Part of the model did not arrive. Check the connection and try again.' : 'This browser has no working WebGPU or WebGL 2. Update it, or turn on hardware acceleration in its settings.' })
})
