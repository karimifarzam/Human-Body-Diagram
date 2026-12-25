// Small shared controls, built on Base UI where it has a counterpart.
import { Slider } from '@base-ui/react/slider'
import { Toggle } from '@base-ui/react/toggle'
import { ToggleGroup } from '@base-ui/react/toggle-group'
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { theDirector } from '../actions.ts'
import type { Side } from '../body/atlas.ts'

/** Runs on every frame while the stage is awake, for values too quick for React */
export function useFrame(fn: (dt: number) => void) {
  const f = useRef(fn)
  f.current = fn
  useEffect(() => {
    const stage = theDirector()?.stage
    if (!stage) return
    const run = (dt: number) => {
      f.current(dt)
      return false
    }
    stage.tickers.add(run)
    f.current(0)
    stage.wake()
    return () => void stage.tickers.delete(run)
  }, [])
}

export function Choice<T extends string>({ label, value, options, onChange, small }: { label: string; value: T; options: { value: T; name: string }[]; onChange(v: T): void; small?: boolean }) {
  return (
    <ToggleGroup className={small ? 'choice small' : 'choice'} aria-label={label} value={[value]} onValueChange={(v) => v.length && onChange(v[v.length - 1] as T)}>
      {options.map((o) => <Toggle key={o.value} value={o.value} className="choice-item">{o.name}</Toggle>)}
    </ToggleGroup>
  )
}

export const SideChoice = ({ value, onChange }: { value: Side; onChange(s: Side): void }) => (
  <Choice label="Side of the body" value={value} onChange={onChange} options={[{ value: 'l', name: 'Left' }, { value: 'r', name: 'Right' }]} />
)

interface RangeProps {
  label: string
  value: number
  min?: number
  max?: number
  step?: number
  /** `free`: moved with a pointer rather than step by step */
  onChange(v: number, free: boolean): void
  text?: string
  tone?: string
  vertical?: boolean
  tag?: string
  /** value the filled stretch starts from, marked on the line; the lower end if not given */
  from?: number
}

export function Range({ label, value, min = 0, max = 100, step = 1, onChange, text, tone, vertical, tag, from }: RangeProps) {
  // The thumb keeps its edges inside the line
  const at = (v: number) => `calc(10px + ${(v - min) / (max - min)} * (100% - 20px))`
  const across = (a: number, b: number) => ({ left: at(Math.min(a, b)), width: `calc(${Math.abs(a - b) / (max - min)} * (100% - 20px))`, background: tone })
  return (
    <Slider.Root className="range" value={value} min={min} max={max} step={step} orientation={vertical ? 'vertical' : 'horizontal'} onValueChange={(v, d) => onChange(v as number, d.reason === 'drag' || d.reason === 'track-press')} thumbAlignment="edge">
      <Slider.Control className="range-control">
        <Slider.Track className="range-track">
          {from === undefined ? <Slider.Indicator className="range-fill" style={tone ? { background: tone } : undefined} /> : <><i className="range-fill part" style={across(from, value)} /><i className="range-rest" style={{ left: at(from) }} /></>}
          <Slider.Thumb className="range-thumb" aria-label={label} aria-valuetext={text}>{tag && <output className="range-tag">{tag}</output>}</Slider.Thumb>
        </Slider.Track>
      </Slider.Control>
    </Slider.Root>
  )
}

/** A line of text that leads somewhere in the body */
export const Go = ({ children, onClick, tone, note }: { children: ReactNode; onClick(): void; tone?: string; note?: ReactNode }) => (
  <button className="go" onClick={onClick}>
    {tone && <i className="dot" style={{ background: tone }} />}
    <span>{children}</span>
    {note !== undefined && <span className="go-note">{note}</span>}
  </button>
)

export function Fact({ name, children }: { name: string; children: ReactNode }) {
  return <div className="fact"><dt>{name}</dt><dd>{children}</dd></div>
}

/**
 * One cycle drawn as a line with a playhead: a movement, a heartbeat, or a signal on its way.
 * Drag anywhere on it to move through time.
 */
export function Track({ path, area, marks, label, tone, read, scrub, describe, height = 56 }: {
  path: string
  area?: boolean
  marks: { at: number; name: string; end?: boolean }[]
  label: string
  tone: string
  /** share of the cycle and height of the line there, both 0 to 1 */
  read(): [number, number]
  scrub(t: number): void
  describe(t: number): string
  height?: number
}) {
  const box = useRef<HTMLDivElement>(null)
  const dot = useRef<HTMLDivElement>(null)
  const done = useRef<HTMLDivElement>(null)
  const names = useRef<HTMLOListElement>(null)
  const width = useRef(1)
  // Names sit under their moment, nudged apart where they would touch; if they cannot all fit, only the current one shows
  const arrange = () => {
    const list = names.current
    if (!list) return
    const items = [...list.children] as HTMLElement[], sizes = items.map((x) => x.offsetWidth)
    const gap = 12, room = width.current
    const fits = sizes.reduce((a, b) => a + b + gap, -gap) <= room
    list.toggleAttribute('data-one', !fits)
    const x = marks.map((m, i) => (fits ? m.at * room - (m.end ? sizes[i] : 0) : 0))
    if (fits) {
      for (let i = 1; i < x.length; i++) x[i] = Math.max(x[i], x[i - 1] + sizes[i - 1] + gap)
      for (let i = x.length - 1, right = room; i >= 0; i--) {
        x[i] = Math.min(x[i], right - sizes[i])
        right = x[i] - gap
      }
    }
    items.forEach((e, i) => (e.style.transform = `translateX(${x[i]}px)`))
  }
  const latest = useRef(arrange)
  latest.current = arrange
  useEffect(() => {
    const o = new ResizeObserver(([e]) => {
      width.current = e.contentRect.width
      latest.current()
      theDirector()?.stage.wake()
    })
    o.observe(box.current!)
    void document.fonts?.ready.then(() => latest.current())
    return () => o.disconnect()
  }, [])
  useLayoutEffect(arrange, [marks])
  useFrame(() => {
    const [t, y] = read()
    if (dot.current) dot.current.style.transform = `translate(${t * width.current}px, ${(1 - y) * height}px)`
    if (done.current) done.current.style.clipPath = `inset(-6px ${(1 - t) * 100}% -6px 0)`
    if (names.current) {
      let on = 0
      marks.forEach((m, i) => t >= m.at - 1e-4 && (on = i))
      for (let i = 0; i < names.current.children.length; i++) names.current.children[i].toggleAttribute('data-on', i === on)
    }
  })
  const drag = (e: React.PointerEvent) => {
    const r = box.current!.getBoundingClientRect()
    scrub(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)))
  }
  const line = (cls: string) => (
    <svg className={cls} viewBox="0 0 1000 100" preserveAspectRatio="none" style={{ height }} aria-hidden="true">
      {area && <path d={`${path}L1000 100L0 100Z`} className="track-area" />}
      <path d={path} vectorEffect="non-scaling-stroke" className="track-line" />
    </svg>
  )
  return (
    <div className="track" style={{ '--tone': tone } as React.CSSProperties}>
      <div
        ref={box} className="track-box" role="slider" tabIndex={0} aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(read()[0] * 100)} aria-valuetext={describe(read()[0])}
        style={{ height }}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId)
          drag(e)
        }}
        onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && drag(e)}
        onKeyDown={(e) => {
          const step = { ArrowLeft: -0.02, ArrowRight: 0.02, PageDown: -0.1, PageUp: 0.1 }[e.key]
          if (!step) return
          e.preventDefault()
          e.stopPropagation()
          scrub(Math.min(1, Math.max(0, read()[0] + step)))
        }}
      >
        {line('track-ahead')}
        <div ref={done} className="track-done">{line('')}</div>
        <div ref={dot} className="track-dot" />
      </div>
      <ol ref={names} className="track-marks">
        {marks.map((m) => <li key={m.name}>{m.name}</li>)}
      </ol>
    </div>
  )
}

/** Smooth-enough path through samples of a function on 0..1, for the 1000 by 100 box of a track */
export function plot(f: (t: number) => number, n = 200, lo = 0, hi = 1): string {
  let d = ''
  for (let i = 0; i <= n; i++) {
    const t = i / n
    d += `${i ? 'L' : 'M'}${(t * 1000).toFixed(1)} ${(100 - ((f(t) - lo) / (hi - lo)) * 100).toFixed(1)}`
  }
  return d
}

/** A titled list of places to go; long ones start folded */
export function Links({ title, children }: { title: string; children: ReactNode[] }) {
  const [all, setAll] = useState(false)
  const many = children.length > 7
  return (
    <section className="links">
      <h2>{title}</h2>
      {many && !all ? children.slice(0, 6) : children}
      {many && !all && <button className="more" onClick={() => setAll(true)}>Show {children.length - 6} more</button>}
    </section>
  )
}
