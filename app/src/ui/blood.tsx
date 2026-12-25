// Blood: the beating heart, the rate it beats at, and the way to any vessel.
import { useMemo, useRef } from 'react'
import { focusVessel, theDirector } from '../actions.ts'
import { WAYS } from './ideas.ts'
import { BLOOD_SPEED, breathsFor, ecg, litresPerMinute, phaseAt, phases, PULSE_SPEED, RATES, strokeVolume, VEIN_SPEED } from '../flow/heart.ts'
import { set, use } from '../store.ts'
import { Choice, Fact, Go, Links, plot, Range, SideChoice, Track, useFrame } from './bits.tsx'
import { CloseIcon, PauseIcon, PlayIcon } from './icons.tsx'

const Pace = () => {
  const slow = use((s) => s.slow)
  return (
    <Choice small label="Speed" value={slow ? 'slow' : 'real'} onChange={(v) => set({ slow: v === 'slow', held: false })} options={[{ value: 'slow', name: 'Slow' }, { value: 'real', name: 'Real time' }]} />
  )
}

export function BloodHeading({ pace }: { pace?: boolean }) {
  const vessel = use((s) => s.vessel)
  const e = vessel === null ? null : theDirector()?.stage.atlas.entities[vessel]
  return (
    <header className="heading">
      <h1>{e?.title ?? 'Heart and circulation'}</h1>
      {pace && !e && <Pace />}
      {e && <button className="icon-button" aria-label={`Close ${e.title}`} onClick={() => set({ vessel: null })}><CloseIcon /></button>}
    </header>
  )
}

export function Beat({ bare }: { bare?: boolean }) {
  const bpm = use((s) => s.bpm)
  const held = use((s) => s.held)
  const d = theDirector()
  const curve = useMemo(() => {
    const path = plot((t) => ecg(t, bpm), 320, -0.34, 1.06)
    return { path, y: (t: number) => (ecg(t, bpm) + 0.34) / 1.4 }
  }, [bpm])
  if (!d) return null
  const b = d.stage.body
  return (
    <div className="instrument">
      <button className="play" aria-label={held ? 'Let the heart beat' : 'Hold the heart'} onClick={() => set({ held: !held })}>{held ? <PlayIcon /> : <PauseIcon />}</button>
      <Track
        path={curve.path} label="Place in the heartbeat" tone="var(--artery)" marks={phases(bpm).map((p) => ({ at: p.from, name: p.name }))}
        read={() => {
          const t = b.phases()[0]
          return [t, curve.y(t)]
        }}
        describe={(t) => phaseAt(t, bpm).name}
        scrub={(t) => {
          set({ held: true })
          b.beat(t)
          d.stage.wake()
        }}
      />
      {!bare && <Pace />}
    </div>
  )
}

const seconds = (s: number) => (s < 1.5 ? '1 second' : `${Math.round(s)} seconds`)

export function BloodDetails() {
  const bpm = use((s) => s.bpm)
  const vessel = use((s) => s.vessel)
  const side = use((s) => s.side)
  const say = useRef<HTMLParagraphElement>(null)
  const d = theDirector()
  useFrame(() => {
    if (!d || !say.current) return
    const w = phaseAt(d.stage.body.phases()[0], bpm).say
    if (say.current.textContent !== w) say.current.textContent = w
  })
  if (!d) return null
  const { atlas } = d.stage
  const e = vessel === null ? null : atlas.entities[vessel]
  const far = d.route?.metres ?? 0
  const lymph = !!d.route?.lymph
  const back = lymph || e?.kind === 'Vein'
  const via = d.route?.via ?? []
  return (
    <div className="details">
      {e && (
        <>
          <p className="say">{lymph ? <>{far <= 0.02 ? 'Lymph joins the blood again here' : <>{Math.round(far * 100)} cm from the great veins of the neck, where lymph joins the blood again</>}. No heart drives it: the vessels squeeze by themselves, every movement kneads them, and valves keep the lymph from sinking back.</>
            : far <= 0.02 ? 'Close beside the heart.'
            : e.kind === 'Vein' ? <>{Math.round(far * 100)} cm from the heart. Blood here is on its way back and arrives in about {seconds(far / VEIN_SPEED)}.</>
              : <>{Math.round(far * 100)} cm from the heart. The pulse gets here in {Math.round((far / PULSE_SPEED) * 1000)} milliseconds; the blood itself takes about {seconds(far / BLOOD_SPEED)}.</>}</p>
          {atlas.paired(e) && <div className="view-row"><SideChoice value={side} onChange={(s) => focusVessel(e, s)} /></div>}
          {via.length > 0 && <Links title={lymph ? 'On the way to the neck' : back ? 'On the way to the heart' : 'On the way from the heart'}>{(back ? [...via].reverse() : via).map((x) => <Go key={x.index} onClick={() => focusVessel(x, side)}>{x.title}</Go>)}</Links>}
        </>
      )}
      <section className="rate">
        <div className="contraction-read"><span>Heart rate</span><b>{bpm} <small>beats a minute</small></b></div>
        <Range label="Heart rate" value={bpm} min={42} max={190} onChange={(v) => set({ bpm: v, held: false })} text={`${bpm} beats a minute`} tone="var(--artery)" />
        <div className="presets">{RATES.map((r) => <button key={r.name} aria-pressed={bpm === r.bpm} onClick={() => set({ bpm: r.bpm, held: false })}>{r.name}</button>)}</div>
      </section>
      <dl className="facts">
        <Fact name="Pumped">{litresPerMinute(bpm).toFixed(1)} litres a minute, {strokeVolume(bpm)} ml a beat</Fact>
        <Fact name="One beat">{(60 / bpm).toFixed(2)} seconds</Fact>
        <Fact name="Breathing">{breathsFor(bpm)} breaths a minute</Fact>
        <Fact name="Right now"><p ref={say} className="now" /></Fact>
      </dl>
      <section className="links">
        <h2>Follow the blood to</h2>
        {WAYS.map(([n, where]) => {
          const x = atlas.named(n)
          return x && <Go key={n} onClick={() => focusVessel(x)} note={n}>{where}</Go>
        })}
      </section>
      <p className="quiet">Red vessels carry blood away from the heart and blue ones bring it back. Every beat sends out one pulse, shown slower than life so you can follow it.</p>
    </div>
  )
}
