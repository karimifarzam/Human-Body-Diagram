import { Dialog } from '@base-ui/react/dialog'
import { Tabs } from '@base-ui/react/tabs'
import { lazy, Suspense, useEffect, useLayoutEffect, useState } from 'react'
import { clear, openMode, pump, showBody, showSystem, theDirector } from '../actions.ts'
import type { Sex } from '../body/atlas.ts'
import { SYSTEMS } from '../body/systems.ts'
import { HOME } from '../home.ts'
import { jointOf } from '../move/joints.ts'
import { get, set, use, type Mode } from '../store.ts'
import { Choice } from './bits.tsx'
import { Beat, BloodDetails, BloodHeading } from './blood.tsx'
import { BloodTab, BodyTab, ChevronIcon, CloseIcon, MoveTab, SearchIcon, SettingsIcon, SignalTab, WholeIcon } from './icons.tsx'
import { Control, Details, Heading, Inspector, Suggestions, useSelected } from './inspector.tsx'
import { Labels } from './labels.tsx'
import { Depth, Lineup } from './lineup.tsx'
import { MoveHeading, MovementList, Score, Transport, useMovement } from './moves.tsx'
import { SignalDetails, SignalHeading, SignalTrack, useTarget } from './signals.tsx'

// The first picture does without these. They arrive right after it, or as soon as someone asks for them.
const SearchDialog = lazy(() => import('./search.tsx'))
const Settings = lazy(() => import('./settings.tsx'))
const Sheet = lazy(() => import('./sheet.tsx'))
const ReportPanel = lazy(() => import('../case/panel.tsx'))
const Callouts = lazy(() => import('../case/callouts.tsx'))
const Ask = lazy(() => import('../case/ask.tsx'))

const MODES: { key: Mode; name: string; icon: () => React.ReactNode }[] = [
  { key: 'explore', name: 'Explore', icon: BodyTab },
  { key: 'move', name: 'Move', icon: MoveTab },
  { key: 'blood', name: 'Blood', icon: BloodTab },
  { key: 'signals', name: 'Signals', icon: SignalTab },
]

/** Side by side where there is width for it, or no height for anything else: a phone on its side is `low`. The same breaks are in app.css. */
const LOW = '(min-width: 640px) and (max-height: 480px)', WIDE = '(min-width: 880px)'
type Layout = 'narrow' | 'low' | 'wide'
const layoutNow = (): Layout => (matchMedia(LOW).matches ? 'low' : matchMedia(WIDE).matches ? 'wide' : 'narrow')

function useLayout() {
  const [layout, setLayout] = useState(layoutNow)
  useEffect(() => {
    const on = () => setLayout(layoutNow())
    const all = [LOW, WIDE].map((q) => matchMedia(q))
    all.forEach((m) => m.addEventListener('change', on))
    return () => all.forEach((m) => m.removeEventListener('change', on))
  }, [])
  return layout
}

function Modes() {
  const mode = use((s) => s.mode)
  return (
    <Tabs.Root value={mode} onValueChange={(v) => openMode(v as Mode)} className="modes">
      <Tabs.List className="modes-list" aria-label="View">
        {MODES.map((m) => <Tabs.Tab key={m.key} value={m.key} className="mode"><m.icon />{m.name}</Tabs.Tab>)}
        <Tabs.Indicator className="modes-mark" />
      </Tabs.List>
    </Tabs.Root>
  )
}

/** Which of the two bodies is on show. Hers is on its way as soon as someone reaches for the switch. */
function Bodies({ ready }: { ready: boolean }) {
  const coming = use((s) => s.coming)
  const body = use((s) => (s.coming ? 'female' : s.body))
  const missed = use((s) => s.missed)
  useEffect(() => {
    if (!missed) return
    const t = setTimeout(() => set({ missed: false }), 7000)
    return () => clearTimeout(t)
  }, [missed])
  return (
    <div className="bodies" inert={!ready} data-coming={coming || undefined} onPointerEnter={() => void theDirector()?.stage.fetchHer().catch(() => {})}>
      <Choice<Sex> small label="Body" value={body} onChange={(b) => void showBody(b, true)} options={[{ value: 'male', name: 'Male' }, { value: 'female', name: 'Female' }]} />
      <p role="status">{missed && 'The female body did not arrive. Check the connection and try again.'}</p>
    </div>
  )
}

function SearchButton({ short }: { short: boolean }) {
  return <button className="search-button" onClick={() => set({ search: true })}><SearchIcon /><span>{short ? 'Search the body' : 'Search muscles, bones, movements'}</span><kbd>/</kbd></button>
}

/** Settings, and until they are here a button that remembers it was pressed */
function SettingsButton({ ready }: { ready: boolean }) {
  const [asked, ask] = useState(false)
  const button = <button className="icon-button" aria-label="Settings" onClick={() => ask(true)}><SettingsIcon /></button>
  return ready || asked ? <Suspense fallback={button}><Settings open={asked} /></Suspense> : button
}

/** Tell the camera how much of the window the interface covers, so the body sits in what is left */
function useRoom(deps: unknown[]) {
  useLayoutEffect(() => {
    const measure = () => {
      const d = theDirector()
      if (!d) return
      const box = { l: 0, t: 0, r: 0, b: 0 }
      for (const el of document.querySelectorAll<HTMLElement>('[data-dock]')) {
        const r = el.getBoundingClientRect()
        if (!r.width || !r.height) continue
        const pad = Number(el.dataset.pad ?? 12)
        if (el.dataset.dock === 'left') box.l = Math.max(box.l, r.right + pad)
        if (el.dataset.dock === 'right') box.r = Math.max(box.r, innerWidth - r.left + pad)
        if (el.dataset.dock === 'top') box.t = Math.max(box.t, r.bottom + pad)
        if (el.dataset.dock === 'bottom') box.b = Math.max(box.b, innerHeight - r.top + pad)
      }
      d.stage.setInset(box, d.stage.body.samples() < 0)
    }
    measure()
    const o = new ResizeObserver(measure)
    document.querySelectorAll('[data-dock]').forEach((el) => o.observe(el))
    addEventListener('resize', measure)
    return () => {
      o.disconnect()
      removeEventListener('resize', measure)
    }
  }, deps)
}

export function App() {
  const layout = useLayout()
  const wide = layout !== 'narrow'
  const mode = use((s) => s.mode)
  const loaded = use((s) => s.loaded)
  const failed = use((s) => s.failed)
  const theme = use((s) => s.theme)
  const round = use((s) => s.round)
  const search = use((s) => s.search)
  const report = use((s) => s.report)
  const asking = use((s) => s.asking)
  const e = useSelected()
  const ready = theDirector() !== null && !failed
  useEffect(() => {
    document.documentElement.dataset.look = theme
    document.querySelector('meta[name=theme-color]')?.setAttribute('content', theme === 'light' ? '#f2f2f2' : '#000000')
  }, [theme])
  useRoom([layout, mode, ready, e?.index, loaded === 1, round, !!report])
  useKeys()
  return (
    <div className="app" data-mode={mode} data-wide={wide || undefined} data-ready={loaded === 1 || undefined}>
      <Labels />
      {report && <Suspense><Callouts few={!wide} /></Suspense>}
      <i className="scrim" />
      <header className="top" data-dock="top" data-pad="4">
        {wide && <p className="brand">{HOME && <><a href={HOME.url}>{HOME.name}</a><i aria-hidden="true">/</i></>}<span>Human body</span></p>}
        <Bodies ready={ready} />
        {wide && <Modes />}
        <div className="top-end">
          <SearchButton short={!wide} />
          <button className="icon-button" aria-label="See the whole body" onClick={() => (mode === 'move' ? theDirector()?.frameMovement() : theDirector()?.stage.home())}><WholeIcon /></button>
          <SettingsButton ready={loaded === 1} />
        </div>
      </header>
      {ready && (wide ? <Wide key={round} mode={mode} low={layout === 'low'} /> : <Narrow key={round} mode={mode} />)}
      {failed && <Failed why={failed} />}
      {(loaded === 1 || search) && <Suspense><SearchDialog /></Suspense>}
      {asking && <Suspense><Ask /></Suspense>}
      <div id="sheets" />
    </div>
  )
}

function Wide({ mode, low }: { mode: Mode; low: boolean }) {
  const e = useSelected()
  const report = use((s) => s.report)
  return (
    <>
      {mode === 'move' && !low && <i className="scrim start" />}
      <aside className="left" data-dock="left" data-pad="8">
        {mode === 'explore' && !report && <Depth />}
        {mode === 'move' && !low && <div className="scroll"><MovementList /></div>}
      </aside>
      <aside className="right" data-dock="right" data-pad="16">
        <div className="scroll">
          {mode === 'explore' && (e ? <Inspector /> : report ? <Suspense><ReportPanel /></Suspense> : <Suggestions />)}
          {mode === 'move' && <>{low ? <PickMovement /> : <MoveHeading />}<Score /></>}
          {mode === 'blood' && <><BloodHeading /><BloodDetails /></>}
          {mode === 'signals' && <><SignalHeading /><SignalDetails /></>}
        </div>
      </aside>
      <footer className="bottom" data-dock="bottom" data-pad="14">
        {mode === 'explore' && <Lineup />}
        {mode === 'move' && <Transport />}
        {mode === 'blood' && <Beat />}
        {mode === 'signals' && <SignalTrack />}
      </footer>
    </>
  )
}

function Narrow({ mode }: { mode: Mode }) {
  const e = useSelected()
  const m = useMovement()
  const target = useTarget()
  const report = use((s) => s.report)
  const joint = e && jointOf(theDirector()!.stage.atlas, e)
  const told = mode === 'explore' && !e && !!report
  const finding = use((s) => s.finding)
  const peek = told ? (finding === null ? 158 : 172) : mode === 'explore' ? (e?.muscle ? 186 : joint ? (joint.ways.length > 1 ? 216 : 202) : 108) : mode === 'signals' && !target ? 176 : 164
  return (
    <>
      {mode === 'explore' && !e && !told && <aside className="left"><Depth /></aside>}
      <footer className="bottom" data-dock="bottom" data-pad="8" style={mode !== 'explore' || e || told ? { height: peek + 58, visibility: 'hidden' } : undefined}>
        {mode === 'explore' && !e && !told && <Lineup short />}
      </footer>
      <Suspense><Sheet open={mode !== 'explore' || !!e || told} peek={peek} id={`${mode}${e?.index ?? ''}${m?.id ?? ''}${told && finding}`} label="Details">
        {told && <ReportPanel narrow />}
        {mode === 'explore' && e && <article className="inspector"><Heading e={e} /><Control e={e} /><Details e={e} /></article>}
        {mode === 'move' && m && (
          <>
            <PickMovement />
            <Transport bare />
            <Score speed />
          </>
        )}
        {mode === 'blood' && <><BloodHeading pace /><Beat bare /><BloodDetails /></>}
        {mode === 'signals' && <><SignalHeading clock />{target && <SignalTrack bare />}<SignalDetails /></>}
      </Sheet></Suspense>
      <nav className="tabbar"><Modes /></nav>
    </>
  )
}

/** The movement's name, which opens the list where there is no room to keep it in view */
function PickMovement() {
  const m = useMovement()
  const [list, setList] = useState(false)
  return (
    <header className="heading">
      <Dialog.Root open={list} onOpenChange={setList}>
        <Dialog.Trigger className="pick-move" title="Choose another movement"><h1>{m?.name}</h1><ChevronIcon /></Dialog.Trigger>
        <Dialog.Portal>
          <Dialog.Backdrop className="veil" />
          <Dialog.Popup className="sheetlike full">
            <header className="heading"><Dialog.Title render={<h1 />}>Movements</Dialog.Title><Dialog.Close className="icon-button" aria-label="Close"><CloseIcon /></Dialog.Close></header>
            <MovementList onPick={() => setList(false)} />
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>
    </header>
  )
}

const Failed = ({ why }: { why: string }) => (
  <div className="failed" role="alert">
    <h1>The body could not be drawn</h1>
    <p>{why}</p>
    <button className="solid-button" onClick={() => location.reload()}>Try again</button>
  </div>
)

function useKeys() {
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const d = theDirector()
      const t = e.target instanceof Element ? e.target : document.body
      if (e.key === 'k' && (e.metaKey || e.ctrlKey)) {
        e.preventDefault()
        set({ search: !get().search })
        return
      }
      if (!d || e.metaKey || e.ctrlKey || e.altKey || t.closest('input:not([type=range]), textarea, [role=dialog]')) return
      const s = get()
      if (e.key === '/') {
        e.preventDefault()
        set({ search: true })
      } else if (t.closest('[role=slider], input, [role=tab]') && /^Arrow|^Page|^Home|^End/.test(e.key)) return
      else if (e.key.startsWith('Arrow')) {
        e.preventDefault()
        const [x, y] = { ArrowLeft: [-0.16, 0], ArrowRight: [0.16, 0], ArrowUp: [0, -0.12], ArrowDown: [0, 0.12] }[e.key]!
        d.stage.turn(-x, -y)
      } else if (e.key === '+' || e.key === '=') d.stage.zoomBy(0.86)
      else if (e.key === '-') d.stage.zoomBy(1.16)
      else if (e.key === '0') s.mode === 'move' ? d.frameMovement() : d.stage.home()
      else if (e.key === 'Escape' && s.mode === 'explore') clear()
      else if (e.key === ' ' && !t.closest('button, a')) {
        e.preventDefault()
        if (s.mode === 'move') set({ playing: !s.playing })
        else if (s.mode === 'explore') pump()
      } else if (e.key === 'b') void showBody(s.body === 'male' ? 'female' : 'male', true)
      else if (/^[1-9]$/.test(e.key) && s.mode === 'explore') showSystem(SYSTEMS[Number(e.key) - 1].key)
    }
    addEventListener('keydown', on)
    return () => removeEventListener('keydown', on)
  }, [])
}
