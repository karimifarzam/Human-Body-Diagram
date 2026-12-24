// Move: pick a movement, watch it, and read what every muscle does along the way.
import { useEffect, useMemo, useRef } from 'react'
import { openMovement, select, theDirector } from '../actions.ts'
import { MOVEMENTS, REGIONS, type Movement } from '../move/library.ts'
import { STEPS, type Row } from '../move/player.ts'
import { loadable, progress } from '../move/run.ts'
import { set, use } from '../store.ts'
import { Choice, plot, SideChoice, Track, useFrame } from './bits.tsx'
import { PauseIcon, PlayIcon } from './icons.tsx'

export const useMovement = (): Movement | undefined => {
  const id = use((s) => s.movement)
  return MOVEMENTS.find((m) => m.id === id)
}

export function MovementList({ onPick }: { onPick?(): void }) {
  const now = use((s) => s.movement)
  const list = useRef<HTMLElement>(null)
  // A movement opened from a link, the search or a muscle may lie further down the list
  useEffect(() => { list.current?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' }) }, [now])
  return (
    <nav className="moves" aria-label="Movements" ref={list}>
      {REGIONS.map((r) => (
        <section key={r}>
          <h2>{r}</h2>
          {MOVEMENTS.filter((m) => m.region === r).map((m) => (
            <button key={m.id} className="move" aria-current={m.id === now || undefined} onClick={() => {
              openMovement(m)
              onPick?.()
            }}>{m.name}</button>
          ))}
        </section>
      ))}
    </nav>
  )
}

const WALK = [{ at: 0, name: 'Heel lands' }, { at: 0.12, name: 'Foot carries' }, { at: 0.42, name: 'Push off' }, { at: 0.62, name: 'Leg swings' }]
const THERE = [{ at: 0, name: 'Move' }, { at: 0.42, name: 'Hold' }, { at: 0.54, name: 'Return' }]

const Speed = () => {
  const speed = use((s) => s.speed)
  return <Choice small label="Speed" value={String(speed)} onChange={(v) => set({ speed: Number(v) })} options={[{ value: '0.25', name: '¼×' }, { value: '0.5', name: '½×' }, { value: '1', name: '1×' }]} />
}

export function Transport({ bare }: { bare?: boolean }) {
  const m = useMovement()
  const playing = use((s) => s.playing)
  const d = theDirector()
  const path = useMemo(() => (m ? plot((t) => (m.cycle ? 0.5 - 0.42 * Math.cos(t * Math.PI * 4) : 0.04 + 0.92 * progress(m, Math.min(t, 0.9999)).k)) : ''), [m])
  if (!m || !d) return null
  const p = d.player
  const height = (t: number) => (m.cycle ? 0.5 - 0.42 * Math.cos(t * Math.PI * 4) : 0.04 + 0.92 * progress(m, Math.min(t, 0.9999)).k)
  const marks = m.cycle ? WALK : THERE
  return (
    <div className="instrument">
      <button className="play" onClick={() => set({ playing: !playing })} aria-label={playing ? 'Pause' : 'Play'}>{playing ? <PauseIcon /> : <PlayIcon />}</button>
      <Track
        path={path} area label="Place in the movement" tone="var(--t1)" marks={marks}
        read={() => [p.t, height(p.t)]}
        describe={(t) => marks.filter((x) => t >= x.at).pop()?.name ?? ''}
        scrub={(t) => {
          p.scrub(t)
          set({ playing: false })
        }}
      />
      {!bare && <Speed />}
    </div>
  )
}

export function MoveHeading() {
  const m = useMovement()
  return m ? <header className="heading"><h1>{m.name}</h1></header> : null
}

export function MoveSettings({ speed }: { speed?: boolean }) {
  const m = useMovement()
  const side = use((s) => s.side)
  const load = use((s) => s.load)
  if (!m) return null
  return (
    <div className="view-row">
      {m.sides === 'one' && <SideChoice value={side} onChange={(s) => set({ side: s })} />}
      {loadable(m) && <Choice small label={`Resistance from ${m.against}`} value={load} onChange={(v) => set({ load: v })} options={[{ value: 'none', name: 'No weight' }, { value: 'light', name: 'Light' }, { value: 'heavy', name: 'Heavy' }]} />}
      {speed && <Speed />}
    </div>
  )
}

export function Score({ speed }: { speed?: boolean }) {
  const m = useMovement()
  const load = use((s) => s.load)
  const side = use((s) => s.side)
  const solo = use((s) => s.solo)
  const play = useRef<HTMLDivElement>(null)
  const d = theDirector()
  // Rows are sampled by the player as the movement starts; load and side change their curves
  const rows = useMemo(() => (d && m ? d.player.rows.filter((r) => r.listed) : []), [m, side, load, d?.player.rows])
  useFrame(() => {
    if (d && play.current) play.current.style.setProperty('--t', String(d.player.t))
  })
  if (!m || !d) return null
  // Light work would be hard to read against a scale of 100%, so the charts share the tallest peak
  const top = Math.max(0.4, ...rows.flatMap((r) => [...r.effort]))
  const work = rows.filter((r) => r.part.role === 'work'), slack = rows.filter((r) => r.part.role === 'yield')
  const drag = (e: React.PointerEvent) => {
    const r = play.current!.getBoundingClientRect()
    d.player.scrub(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)))
    set({ playing: false })
  }
  return (
    <div className="score">
      <p className="say">{m.say}</p>
      <MoveSettings speed={speed} />
      <div ref={play} className="score-rows">
        {work.map((r) => <Line key={`${r.title}${r.part.side}`} r={r} load={load} top={top} drag={drag} on={solo === r.entity.index} />)}
      </div>
      <p className="quiet legend"><i className="key full" />Shortening <i className="key hollow" />Lengthening or holding</p>
      {slack.length > 0 && (
        <section className="links">
          <h2>Lets go and is stretched</h2>
          {slack.map((r) => <button key={r.title} className="go" onClick={() => set({ solo: solo === r.entity.index ? null : r.entity.index })} aria-pressed={solo === r.entity.index}><span>{r.title}</span></button>)}
        </section>
      )}
      <p className="quiet">Effort is a teaching estimate for {m.against}, as a share of each muscle’s maximum.</p>
    </div>
  )
}

function Line({ r, load, top, on, drag }: { r: Row; load: string; top: number; on: boolean; drag(e: React.PointerEvent): void }) {
  const d = theDirector()!
  const pct = useRef<HTMLSpanElement>(null), doing = useRef<HTMLSpanElement>(null)
  // Filled where the muscle shortens, outlined where it holds or gives way
  const [outline, filled] = useMemo(() => {
    const y = (i: number) => (30 - Math.min(1, r.effort[i] / top) * 28).toFixed(1)
    const x = (i: number) => ((i / STEPS) * 1000).toFixed(1)
    let line = '', fill = '', open = false
    for (let i = 0; i <= STEPS; i++) {
      line += `${i ? 'L' : 'M'}${x(i)} ${y(i)}`
      const short = i < STEPS && r.way[i] < 0
      if (short && !open) fill += `M${x(i)} 30L${x(i)} ${y(i)}`
      if (short) fill += `L${x(i + 1)} ${y(i + 1)}`
      if (!short && open) fill += `L${x(i)} 30Z`
      if (short && i === STEPS - 1) fill += `L1000 30Z`
      open = short && i !== STEPS - 1
    }
    return [line, fill]
  }, [r, load, top])
  useFrame(() => {
    if (pct.current) pct.current.textContent = `${Math.round(d.player.effortOf(r) * 100)}%`
    if (doing.current) {
      const w = d.player.doing(r)
      if (doing.current.textContent !== w) doing.current.textContent = w
    }
  })
  return (
    <div className="line" data-on={on || undefined}>
      <button className="line-name" aria-pressed={on} onClick={() => set({ solo: on ? null : r.entity.index })} onDoubleClick={() => select(r.entity, { side: r.part.side })}>
        <span className="line-title">{r.title}{r.across && <small> other side</small>}</span>
        <span className="line-doing" ref={doing} />
        <span className="line-pct" ref={pct} />
      </button>
      <svg
        viewBox="0 0 1000 31" preserveAspectRatio="none" aria-hidden="true"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId)
          drag(e)
        }}
        onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && drag(e)}
      >
        <path d={`${outline}L1000 30L0 30Z`} className="line-ground" />
        <path d={filled} className="line-fill" />
        <path d={outline} className="line-edge" vectorEffect="non-scaling-stroke" />
      </svg>
      <i className="line-head" aria-hidden="true" />
    </div>
  )
}
