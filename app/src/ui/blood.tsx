// Blood: the beating heart, the rate it beats at, and the way to any vessel.
import { useMemo, useRef, useState } from 'react'
import { focusVessel, theDirector } from '../actions.ts'
import { BLOOD_SPEED, breathsFor, ecg, litresPerMinute, phaseAt, phases, PULSE_SPEED, RATES, strokeVolume } from '../flow/heart.ts'
import { set, use } from '../store.ts'
import { Choice, Fact, Go, plot, Range, SideChoice, Track, useFrame } from './bits.tsx'
import { CloseIcon, PauseIcon, PlayIcon } from './icons.tsx'

const WAYS: [string, string][] = [
  ['Left coronary artery', 'Heart muscle'], ['Internal carotid artery', 'Brain'], ['Left renal artery', 'Kidney'], ['Common hepatic artery', 'Liver'],
  ['Radial artery', 'Wrist pulse'], ['Femoral artery', 'Thigh'], ['Dorsalis pedis artery', 'Top of the foot'],
]

const Pace = ({ after }: { after?(): void }) => {
  const slow = use((s) => s.slow)
  return (
    <Choice small label="Speed" value={slow ? 'slow' : 'real'} onChange={(v) => {
      set({ slow: v === 'slow' })
      after?.()
    }} options={[{ value: 'slow', name: 'Slow' }, { value: 'real', name: 'Real time' }]} />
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
  const slow = use((s) => s.slow)
  const [held, setHeld] = useState(false)
  const d = theDirector()
  const curve = useMemo(() => {
    const path = plot((t) => ecg(t, bpm), 320, -0.34, 1.06)
    return { path, y: (t: number) => (ecg(t, bpm) + 0.34) / 1.4 }
  }, [bpm])
  if (!d) return null
  const b = d.stage.body
  const go = () => {
    const k = slow ? 0.22 : 1
    b.vitals(true, bpm * k, breathsFor(bpm) * k)
    setHeld(false)
    d.stage.wake()
  }
  return (
    <div className="instrument">
      <button className="play" aria-label={held ? 'Let the heart beat' : 'Hold the heart'} onClick={() => {
        if (held) return go()
        b.vitals(true, 0, 0)
        setHeld(true)
      }}>{held ? <PlayIcon /> : <PauseIcon />}</button>
      <Track
        path={curve.path} label="Place in the heartbeat" tone="var(--artery)" marks={phases(bpm).map((p) => ({ at: p.from, name: p.name }))}
        read={() => {
          const t = b.phases()[0]
          return [t, curve.y(t)]
        }}
        describe={(t) => phaseAt(t, bpm).name}
        scrub={(t) => {
          b.vitals(true, 0, 0)
          b.beat(t)
          setHeld(true)
          d.stage.wake()
        }}
      />
      {!bare && <Pace after={() => setHeld(false)} />}
    </div>
  )
}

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
  return (
    <div className="details">
      {e && (
        <>
          <p className="say">{far > 0.02 ? <>{Math.round(far * 100)} cm from the heart. The pulse gets here in {Math.round((far / PULSE_SPEED) * 1000)} milliseconds; the blood itself takes about {Math.max(1, Math.round(far / BLOOD_SPEED))} {far / BLOOD_SPEED < 1.5 ? 'second' : 'seconds'}.</> : 'Close beside the heart.'}</p>
          {atlas.paired(e) && <div className="view-row"><SideChoice value={side} onChange={(s) => focusVessel(e, s)} /></div>}
        </>
      )}
      <section className="rate">
        <div className="contraction-read"><span>Heart rate</span><b>{bpm} <small>beats a minute</small></b></div>
        <Range label="Heart rate" value={bpm} min={42} max={190} onChange={(v) => set({ bpm: v })} text={`${bpm} beats a minute`} tone="var(--artery)" />
        <div className="presets">{RATES.map((r) => <button key={r.name} aria-pressed={bpm === r.bpm} onClick={() => set({ bpm: r.bpm })}>{r.name}</button>)}</div>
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
      <p className="quiet">Red vessels carry blood away from the heart and blue ones bring it back. Pulses are slowed so you can follow them.</p>
    </div>
  )
}
