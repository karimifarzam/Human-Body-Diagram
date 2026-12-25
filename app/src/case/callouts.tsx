// The names of a report's findings, written beside the body with a line to each, as on the plates of an atlas.
import { useEffect, useRef } from 'react'
import { theDirector } from '../actions.ts'
import { use } from '../store.ts'
import { point, theScene } from './open.ts'
import { STATES } from './format.ts'
import { spread } from './spread.ts'

const LEAST = 21

export default function Callouts({ few }: { few: boolean }) {
  const report = use((s) => s.report)
  const mode = use((s) => s.mode)
  const after = use((s) => s.after)
  const finding = use((s) => s.finding)
  const selected = use((s) => s.selected)
  const labels = use((s) => s.labels)
  const round = use((s) => s.round)
  const box = useRef<HTMLDivElement>(null), lines = useRef<SVGSVGElement>(null)
  const d = theDirector()
  const show = !!report && labels && mode === 'explore' && selected === null
  // The most telling ones, if there are too many or there is little room
  const items = !report ? [] : few ? report.items.filter((i) => i.n === finding)
    : [...report.items].sort((a, b) => Number(b.n === finding) - Number(a.n === finding) || STATES.indexOf(a.state) - STATES.indexOf(b.state)).slice(0, 12).sort((a, b) => a.n - b.n)
  const key = items.map((i) => i.n).join()
  useEffect(() => {
    const scene = theScene()
    if (!show || !d || !scene || !box.current || !lines.current) return
    const { stage } = d
    const names = [...box.current.children] as HTMLElement[], paths = [...lines.current.querySelectorAll('path')], dots = [...lines.current.querySelectorAll('circle')]
    const size = names.map((n) => ({ w: n.offsetWidth, h: n.offsetHeight }))
    const now = names.map(() => ({ x: NaN, y: NaN, side: 0 }))
    let raf = 0
    const place = () => {
      cancelAnimationFrame(raf)
      raf = 0
      const at = items.map((i) => scene.anchor(i))
      // What is there twice has its line on one side, and yet no name should lie on the other
      const p = stage.project([...at, ...at.filter((_, k) => items[k].side === 'both').map(([x, y, z]) => [-x, y, z])].flat())
      const free = stage.free(), far = few ? 40 : 96
      const xs = items.map((_, k) => p[k * 3]), ys = items.map((_, k) => p[k * 3 + 1])
      const mid = (Math.min(...xs) + Math.max(...xs)) / 2, wide = [...p].filter((_, k) => k % 3 === 0), lo = Math.min(...wide), hi = Math.max(...wide)
      // Once on a side, a name stays there until it clearly belongs on the other
      items.forEach((_, k) => {
        const s = now[k].side
        const by = items.length === 1 ? (free.l + free.r) / 2 : mid
        now[k].side = s && Math.abs(xs[k] - by) < 26 ? s : xs[k] < by ? -1 : 1
      })
      let still = true
      for (const side of [-1, 1]) {
        const own = items.map((_, k) => k).filter((k) => now[k].side === side).sort((a, b) => ys[a] - ys[b])
        if (!own.length) continue
        const w = Math.max(...own.map((k) => size[k].w))
        const edge = side < 0 ? Math.max(free.l + w, Math.min(lo - far, free.r - w * 2)) : Math.min(free.r - w, Math.max(hi + far, free.l + w * 2))
        const gap = Math.max(LEAST, Math.min(...[Math.max(...own.map((k) => size[k].h)) + 5, (free.b - free.t) / own.length]))
        const y = spread(own.map((k) => ys[k]), gap, free.t + 14, free.b - 14)
        own.forEach((k, i) => {
          const c = now[k]
          const ease = Number.isNaN(c.x) ? 1 : 0.24
          c.x = Number.isNaN(c.x) ? edge : c.x + (edge - c.x) * ease
          c.y = Number.isNaN(c.y) ? y[i] : c.y + (y[i] - c.y) * ease
          if (Math.abs(c.x - edge) > 0.4 || Math.abs(c.y - y[i]) > 0.4) still = false
        })
      }
      items.forEach((_, k) => {
        const { x, y, side } = now[k], out = p[k * 3 + 2] > 0
        names[k].style.transform = `translate(${side < 0 ? x - size[k].w : x}px, ${y - size[k].h / 2}px)`
        names[k].style.visibility = paths[k].style.visibility = dots[k].style.visibility = out ? 'visible' : 'hidden'
        const from = x - side * 5, bend = from - side * 14
        paths[k].setAttribute('d', `M${from.toFixed(1)} ${y.toFixed(1)}H${bend.toFixed(1)}L${xs[k].toFixed(1)} ${ys[k].toFixed(1)}`)
        dots[k].setAttribute('cx', xs[k].toFixed(1))
        dots[k].setAttribute('cy', ys[k].toFixed(1))
      })
      if (!still) raf = requestAnimationFrame(place)
    }
    stage.followers.add(place)
    addEventListener('resize', place)
    place()
    return () => {
      cancelAnimationFrame(raf)
      stage.followers.delete(place)
      removeEventListener('resize', place)
    }
  }, [d, show, key, report, round, few])
  if (!show) return null
  return (
    <div className="callouts" aria-hidden="true">
      <svg ref={lines}>{items.map((i) => <g key={i.n} data-on={i.n === finding || undefined} style={{ '--tone': i.state === 'landmark' ? 'var(--t2)' : `var(--${i.state})` } as React.CSSProperties}><path /><circle r="3.5" /></g>)}</svg>
      <div ref={box}>{items.map((i) => <button key={i.n} tabIndex={-1} data-on={i.n === finding || undefined} data-gone={(after && report.leaving.has(i)) || undefined} onClick={() => point(i.n === finding ? null : i.n)}>{i.label ?? i.title}</button>)}</div>
    </div>
  )
}
