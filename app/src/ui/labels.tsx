// Names that sit on the body: where the selected muscle starts and ends, and what is under the pointer.
import { useEffect, useRef } from 'react'
import { theDirector } from '../actions.ts'
import { use } from '../store.ts'
import { Pivot } from './pivot.tsx'

export function Labels() {
  const selected = use((s) => s.selected)
  const side = use((s) => s.side)
  const mode = use((s) => s.mode)
  const on = use((s) => s.labels)
  const a = useRef<HTMLDivElement>(null), b = useRef<HTMLDivElement>(null)
  const d = theDirector()
  const e = selected === null ? null : d?.stage.atlas.entities[selected] ?? null
  const show = on && mode === 'explore' && !!e?.muscle
  useEffect(() => {
    if (!d || !show || !e) return
    const { stage } = d
    const part = stage.atlas.ids(e, side).find((i) => stage.body.stations(i).length >= 9)
    if (part === undefined) return
    const place = () => {
      const s = stage.body.stations(part)
      const n = s.length / 3
      const ends = [...s.slice(0, 3), ...s.slice((n - 1) * 3), ...s.slice(Math.floor(n / 2) * 3, Math.floor(n / 2) * 3 + 3)]
      const p = stage.project(ends)
      for (const [el, k] of [[a.current, 0], [b.current, 1]] as const) {
        if (!el) continue
        const x = p[k * 3], y = p[k * 3 + 1]
        // Labels lean away from the belly of the muscle
        const left = x < p[6] || (Math.abs(x - p[6]) < 4 && k === 0)
        el.style.transform = `translate(${x}px, ${y}px)`
        el.dataset.side = left ? 'left' : 'right'
        el.style.visibility = p[k * 3 + 2] > 0 ? 'visible' : 'hidden'
      }
    }
    stage.followers.add(place)
    place()
    return () => void stage.followers.delete(place)
  }, [d, e, side, show])
  return (
    <div className="labels" aria-hidden="true">
      <Pivot />
      {show && <><div ref={a} className="pin" style={{ '--tone': 'var(--origin)' } as React.CSSProperties}><span>Starts</span></div><div ref={b} className="pin" style={{ '--tone': 'var(--insertion)' } as React.CSSProperties}><span>Ends</span></div></>}
      <Hover />
    </div>
  )
}

function Hover() {
  const i = use((s) => s.hover)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const follow = (e: PointerEvent) => {
      if (box.current) box.current.style.transform = `translate(${e.clientX}px, ${e.clientY}px)`
    }
    addEventListener('pointermove', follow, { passive: true })
    return () => removeEventListener('pointermove', follow)
  }, [])
  const e = i === null ? null : theDirector()?.stage.atlas.entities[i]
  return <div ref={box} className="hover" data-on={e ? '' : undefined}>{e && <span>{e.title}</span>}</div>
}
