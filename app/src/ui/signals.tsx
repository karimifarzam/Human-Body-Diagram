// Signals: one command on its way from the brain to a muscle, timed in milliseconds.
import { useMemo, useRef, useState } from 'react'
import { select, sendSignal, theDirector } from '../actions.ts'
import { use } from '../store.ts'
import { Go, plot, SideChoice, Track, useFrame } from './bits.tsx'
import { PauseIcon, PlayIcon } from './icons.tsx'

const PICKS: [string, string][] = [
  ['Biceps brachii', 'Bend the elbow'], ['Opponens pollicis', 'Move the thumb'], ['Diaphragm', 'Take a breath'], ['Levator scapulae', 'Shrug'], ['Masseter', 'Bite'],
  ['Rectus femoris', 'Kick'], ['Gastrocnemius', 'Rise on the toes'], ['Extensor hallucis longus', 'Lift the big toe'],
]

export const useTarget = () => {
  const i = use((s) => s.target)
  return i === null ? null : theDirector()?.stage.atlas.entities[i] ?? null
}

export function SignalHeading({ clock }: { clock?: boolean }) {
  const e = useTarget()
  return <header className="heading"><h1>{e ? `Brain to ${e.title[0].toLowerCase()}${e.title.slice(1)}` : 'Nerve signals'}</h1>{clock && e && <Clock />}</header>
}

export function SignalTrack({ bare }: { bare?: boolean }) {
  const e = useTarget()
  const side = use((s) => s.side)
  const d = theDirector()
  const [playing, setPlaying] = useState(true)
  const g = d?.signal
  const view = useMemo(() => {
    if (!g) return null
    // The line climbs as the signal travels and flattens where it waits
    const y = (t: number) => 0.06 + 0.88 * (g.metres ? g.at(g.msAt(t)) / g.metres : 0)
    const cord = g.legs.find((l) => l.speed === 0)
    return { path: plot(y, 240), y, marks: [{ at: 0, name: 'Brain' }, { at: Math.min(0.42, Math.max(0.12, g.share(cord?.t0 ?? 0))), name: cord?.title.includes('brainstem') ? 'Brainstem' : 'Spinal cord' }, { at: g.share(g.arrival), name: 'Muscle' }, { at: 1, name: 'Pull', end: true }] }
  }, [g, e, side])
  if (!d || !g || !view) return null
  return (
    <div className="instrument">
      <button className="play" aria-label={playing ? 'Pause' : 'Play'} onClick={() => {
        d.playSignal(!playing)
        setPlaying(!playing)
      }}>{playing ? <PauseIcon /> : <PlayIcon />}</button>
      <Track
        path={view.path} label="Place along the nerve" tone="var(--nerve)" marks={view.marks}
        read={() => {
          const t = g.share(d.ms)
          return [t, view.y(t)]
        }}
        describe={(t) => `${Math.round(g.msAt(t))} milliseconds`}
        scrub={(t) => {
          d.scrubSignal(g.msAt(t))
          setPlaying(false)
        }}
      />
      {!bare && <Clock />}
    </div>
  )
}

function Clock() {
  const d = theDirector()!
  const n = useRef<HTMLSpanElement>(null)
  useFrame(() => {
    if (n.current && d.signal) n.current.textContent = Math.min(d.ms, d.signal.ms).toFixed(1)
  })
  return <p className="clock"><b><span ref={n} /> ms</b><span>since the brain fired</span></p>
}

export function SignalDetails() {
  const e = useTarget()
  const side = use((s) => s.side)
  const list = useRef<HTMLOListElement>(null)
  const d = theDirector()
  const g = d?.signal
  useFrame(() => {
    if (!d?.signal || !list.current) return
    const on = d.signal.legs.findIndex((l) => d.ms >= l.t0 && d.ms < l.t1)
    for (let i = 0; i < list.current.children.length; i++) {
      list.current.children[i].toggleAttribute('data-on', i === on)
      list.current.children[i].toggleAttribute('data-past', on >= 0 ? i < on : d.ms > 0)
    }
  })
  if (!d) return null
  const { atlas } = d.stage
  return (
    <div className="details">
      {e && g ? (
        <>
          <p className="say">The command covers {g.metres < 1 ? `${Math.round(g.metres * 100)} cm` : `${g.metres.toFixed(2)} metres`} in {Math.round(g.arrival)} milliseconds. It starts on the {g.brainSide === 'l' ? 'left' : 'right'} of the brain, because the pathway crosses over on its way down.</p>
          {atlas.paired(e) && <div className="view-row"><SideChoice value={side} onChange={(s) => sendSignal(e, s)} /></div>}
          <ol ref={list} className="route">
            {g.legs.map((l, i) => (
              <li key={i}>
                <button className="leg" disabled={!l.entity} onClick={() => l.entity && select(l.entity, { side })}>{l.title}</button>
                <span className="leg-time">{fmt(l.t1 - l.t0)} ms</span>
                {(l.say || l.speed > 0) && <p>{l.say || `${Math.max(1, Math.round((l.to - l.from) * 100))} cm at ${Math.round(l.speed)} metres a second`}</p>}
              </li>
            ))}
          </ol>
        </>
      ) : <p className="say">Every movement starts as a small electrical pulse in the brain. Choose a muscle and follow its command all the way down.</p>}
      <section className="links">
        <h2>Send a command</h2>
        {PICKS.map(([n, what]) => {
          const x = atlas.named(n)
          return x && <Go key={n} onClick={() => sendSignal(x)} note={n}>{what}</Go>
        })}
      </section>
      <p className="quiet">You can also search for any muscle. Everything here is shown far slower than life; speeds are typical for a healthy adult.</p>
    </div>
  )
}

const fmt = (ms: number) => (ms < 9.95 ? ms.toFixed(1) : Math.round(ms))
