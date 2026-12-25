// The pivot of a joint, drawn on the body: the point it turns about, the line it turns around, and how far it has gone.
import { useEffect, useRef } from 'react'
import { theDirector } from '../actions.ts'
import { least, midline } from '../move/joints.ts'
import { use, watch } from '../store.ts'

type V = [number, number, number]
const add = (a: V, b: V, k = 1): V => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
const dot = (a: V, b: V) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
const cross = (a: V, b: V): V => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
const size = (a: V) => Math.hypot(...a)
const unit = (a: V): V => add([0, 0, 0], a, 1 / (size(a) || 1))

/** One place where an angle turns: the centre, the axis, and its share of the angle */
interface Hinge { p: V; a: V; k: number }

const hinges = (axes: Float32Array): Hinge[] =>
  Array.from({ length: axes.length / 7 }, (_, i) => ({ p: [axes[i * 7], axes[i * 7 + 1], axes[i * 7 + 2]], a: [axes[i * 7 + 3], axes[i * 7 + 4], axes[i * 7 + 5]], k: axes[i * 7 + 6] }))

/** The hinge that stands for all: the one that does most of it, or the middle of a chain such as the spine */
function main(all: Hinge[]): Hinge {
  const top = all.reduce((a, b) => (Math.abs(b.k) > Math.abs(a.k) ? b : a))
  if (Math.abs(top.k) >= 0.6) return { ...top, a: unit(add([0, 0, 0], top.a, Math.sign(top.k))) }
  let p: V = [0, 0, 0], a: V = [0, 0, 0], n = 0
  for (const h of all) {
    p = add(p, h.p, Math.abs(h.k))
    a = add(a, h.a, h.k)
    n += Math.abs(h.k)
  }
  return { p: add([0, 0, 0], p, 1 / n), a: unit(a), k: 1 }
}

const ARC = 40

/** Left, top, right and bottom on the screen */
export type Box = [number, number, number, number]
/** What the angle takes up right now, so that names can keep clear of it: the number first, then the fan */
export const taken: Box[] = []

export function Pivot() {
  const on = use((s) => s.labels && (s.mode === 'explore' || s.mode === 'move'))
  const root = useRef<SVGSVGElement>(null)
  const d = theDirector()
  useEffect(() => {
    const svg = root.current
    if (!d || !on || !svg) return
    const { stage } = d
    const { atlas, body } = stage
    const part = (n: string) => svg.querySelector<SVGElement>(`[data-p=${n}]`)!
    const [range, sweep, edge, axis, small, centre, words] = ['range', 'sweep', 'edge', 'axis', 'small', 'centre', 'words'].map(part)
    const place = () => {
      const t = d.turning()
      const i = t ? stage.dofs.get(midline(t.way) ? t.way.angle : `${t.way.angle}.${t.side}`) : undefined
      const all = i === undefined ? [] : hinges(body.axes(i))
      svg.toggleAttribute('data-on', all.length > 0)
      taken.length = 0
      if (!t || !all.length) return
      const { way, v } = t
      const h = main(all), many = Math.abs(h.k) === 1 && all.length > 3
      // Sizes are held on the screen, so the drawing stays readable from any distance
      const px = body.view(false)[5] / innerHeight
      const show = (pts: V[]) => {
        const q = stage.project(pts.flat())
        return pts.map((_, k): [number, number] => [q[k * 3], q[k * 3 + 1]])
      }
      const line = (pts: [number, number][]) => pts.map(([x, y], k) => `${k ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('')

      // Every place that takes part: a short stretch of its axis, and a point
      const reach = (way.share ? 24 : many ? 13 : 30) * px
      let path = ''
      let dots = ''
      for (const x of all) {
        const [a, c, b] = show([add(x.p, x.a, -reach), x.p, add(x.p, x.a, reach)])
        if (many || way.share) path += line([a, b])
        dots += `M${c[0].toFixed(1)} ${c[1].toFixed(1)}h0`
      }

      const tips = way.tip && !way.share ? atlas.entities.find((e) => e.name === way.tip) : undefined
      const ids = tips ? (midline(way) ? [...tips.left, ...tips.right] : atlas.ids(tips, t.side)) : []
      let foot = h.p, u: V | null = null, r = 0
      if (ids.length) {
        let tip: V = [0, 0, 0]
        for (const id of ids) tip = add(tip, [...body.centre(id)] as V, 1 / ids.length)
        const out = add(tip, h.p, -1), along = dot(out, h.a)
        const side = add(out, h.a, -along)
        r = size(side)
        if (r > 0.004) {
          u = unit(side)
          // A bone that spins about its own length shows it at its far end
          if (Math.abs(along) > 0.6 * r) foot = add(h.p, h.a, along)
          r = Math.min(150 * px, Math.max(48 * px, 0.72 * r))
        }
      }
      if (!many && !way.share) {
        const far = Math.max(reach, Math.abs(dot(add(foot, h.p, -1), h.a)) + 22 * px), s = Math.sign(dot(add(foot, h.p, -1), h.a)) || 1
        path += line(show([add(h.p, h.a, -reach * s), add(h.p, h.a, far * s)]))
      }
      axis.setAttribute('d', path)
      small.setAttribute('d', dots)
      const [c] = show([foot]), [p] = show([h.p])
      centre.setAttribute('transform', `translate(${p[0].toFixed(1)} ${p[1].toFixed(1)})`)
      centre.toggleAttribute('hidden', many || !!way.share)
      for (const x of [range, sweep, edge, words]) x.toggleAttribute('hidden', !u)
      if (!u) return
      const w = cross(h.a, u), at = (deg: number, k = 1): V => {
        const f = ((deg - v) * Math.PI) / 180
        return add(add(foot, u!, r * k * Math.cos(f)), w, r * k * Math.sin(f))
      }
      const arc = (a: number, b: number) => show(Array.from({ length: ARC + 1 }, (_, k) => at(a + ((b - a) * k) / ARC)))
      const lo = least(way), hi = way.up.to
      const ticks = [lo, 0, hi].map((x) => line(show([at(x, 0.955), at(x, 1.045)]))).join('')
      range.setAttribute('d', line(arc(lo, hi)) + ticks)
      const done = arc(0, v)
      sweep.setAttribute('d', `${line([c, ...done])}Z`)
      edge.setAttribute('d', line([c, done[ARC], ...done.toReversed()]))
      // The number sits just outside the arc, by the moving end
      const [x, y] = done[ARC], dx = x - c[0], dy = y - c[1], l = Math.hypot(dx, dy) || 1
      const mid = x + (dx / l) * 24, base = y + (dy / l) * 18 + 6
      words.setAttribute('x', mid.toFixed(1))
      words.setAttribute('y', base.toFixed(1))
      words.textContent = `${Math.round(Math.abs(v))}°`
      const half = 5 * words.textContent.length + 3
      const [xs, ys] = [0, 1].map((k) => [c, ...done].map((q) => q[k]))
      taken.push([mid - half, base - 16, mid + half, base + 4], [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)])
    }
    stage.followers.add(place)
    const stop = watch(place)
    place()
    return () => {
      stage.followers.delete(place)
      stop()
      taken.length = 0
    }
  }, [d, on])
  return on ? (
    <svg ref={root} className="pivot">
      <path data-p="sweep" />
      <path data-p="range" />
      <path data-p="axis" />
      <path data-p="edge" />
      <path data-p="small" />
      <circle data-p="centre" r="4.5" />
      <text data-p="words" textAnchor="middle" />
    </svg>
  ) : null
}
