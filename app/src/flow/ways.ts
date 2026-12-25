// The tree behind the vessels: how blood gets from the heart to a place, and how lymph gets from there to
// the veins of the neck. Read from the same centrelines that the engine draws.
import type { Atlas, Side } from '../body/atlas.ts'

/** A point on a way: where it is with the body at rest, how far along, the part it lies on, and the lymph nodes it lies in */
export interface Stop { at: [number, number, number]; metres: number; part: number; nodes?: number[] }

/** Bytes a point takes in each stream of the centrelines: place and width, bones, distance, the point before it */
export const LINES = [8, 8, 4, 4]

const key = (k: number, flip: boolean) => k * 2 + (flip ? 1 : 0)

export class Ways {
  private atlas: Atlas
  private n: number
  /** where every point lies in this body, and half the width of its vessel there */
  private xyz: Float32Array
  private r: Float32Array
  private far: Uint16Array
  /** how many points back the way from the heart, or to the neck, goes on; 0 at its end */
  private back: Int32Array
  /** stored part of every point */
  private part: Int32Array
  private first = new Map<number, number[]>()
  /** the lymph nodes that hold a point, under twice its number, plus one for its mirror image */
  private held = new Map<number, number[]>()

  /** `bytes`: the centrelines once unpacked */
  constructor(bytes: Uint8Array, atlas: Atlas) {
    this.atlas = atlas
    const { lines: { points, list, rMax }, lo, hi, parts } = atlas.man
    const own = bytes.slice()
    this.n = points
    const place = new Uint16Array(own.buffer, 0, points * 4)
    this.far = new Uint16Array(own.buffer, points * 16, points * 2)
    this.back = new Int32Array(own.buffer, points * 20, points)
    this.part = new Int32Array(points)
    let at = 0
    for (const [part, length] of list) {
      if (atlas.system[part]) this.first.set(part, [...(this.first.get(part) ?? []), at, at + length - 1])
      this.part.fill(part, at, (at += length))
    }
    atlas.source.forEach((src, i) => {
      if (!atlas.system[i]) return
      parts[src].y?.forEach((held, mirror) => {
        const flip = (mirror === 1) === (src === i)
        for (const k of held ?? []) if (!flip || this.twin(k) !== undefined) this.held.set(key(k, flip), [...(this.held.get(key(k, flip)) ?? []), i])
      })
    })
    this.r = Float32Array.from({ length: points }, (_, k) => (place[k * 4 + 3] / 65535) * rMax)
    this.xyz = Float32Array.from({ length: points * 3 }, (_, i) => lo[i % 3] + (place[((i / 3) | 0) * 4 + (i % 3)] / 65535) * (hi[i % 3] - lo[i % 3]))
    if (atlas.carry) {
      // The second number beside the distance says how much a point goes with the skin
      const moved = atlas.carry(Float32Array.from({ length: points * 4 }, (_, i) => (i % 4 < 3 ? this.xyz[((i / 4) | 0) * 3 + (i % 4)] : this.far[((i / 4) | 0) * 2 + 1] / 65535)))
      for (let k = 0; k < points; k++) if (!parts[this.part[k]].w) for (let c = k * 3; c < k * 3 + 3; c++) this.xyz[c] = moved[c]
    }
  }

  private at(k: number, flip: boolean): [number, number, number] {
    const x = this.xyz[k * 3]
    return [flip ? -x : x, this.xyz[k * 3 + 1], this.xyz[k * 3 + 2]]
  }

  private twin = (k: number) => this.atlas.man.parts[this.part[k]].x

  /** The point before this one, on the side the way is on. `null` at the heart, or where lymph joins the blood. */
  private before(k: number, flip: boolean): [number, boolean] | null {
    const { system, man: { parts } } = this.atlas
    if (!this.back[k]) return null
    const here = this.at(k, flip), up = k - this.back[k]
    if (flip && this.twin(up) === undefined) {
      // Stored apart for left and right from here on: carry on along the vessels of this side
      const flow = parts[this.part[up]].f
      let best = up, least = Infinity
      for (let i = 0; i < this.n; i++) {
        if (this.twin(i) !== undefined || parts[this.part[i]].f !== flow || !system[this.part[i]]) continue
        const [x, y, z] = this.at(i, false)
        const gap = Math.hypot(x - here[0], y - here[1], z - here[2]) - this.r[i]
        if (gap < least) [best, least] = [i, gap]
      }
      return [best, false]
    }
    // A vessel of the right side alone may come from one that is stored for the left and mirrored
    if (this.twin(k) === undefined && this.twin(up) !== undefined) {
      const gap = (f: boolean) => Math.hypot(...this.at(up, f).map((v, c) => v - here[c]))
      return [up, gap(true) + 1e-6 < gap(false)]
    }
    return [up, flip]
  }

  /** Where a vessel or nerve runs with the body at rest, and half its width there; nothing for anything else */
  course(part: number): { at: [number, number, number]; r: number }[] {
    const src = this.atlas.source[part], ends = this.first.get(src) ?? [], out: { at: [number, number, number]; r: number }[] = []
    for (let i = 0; i < ends.length; i += 2) for (let k = ends[i]; k <= ends[i + 1]; k++) out.push({ at: this.at(k, src !== part), r: this.r[k] })
    return out
  }

  /** From the heart to the far end of a vessel, or for lymph from where it joins the blood */
  to(part: number): Stop[] {
    const src = this.atlas.source[part], ends = this.first.get(src)
    if (!ends) return []
    let next: [number, boolean] | null = [ends.reduce((a, b) => (this.far[b * 2] >= this.far[a * 2] ? b : a)), src !== part]
    const way: Stop[] = []
    while (next && way.length < 6000) {
      const [k, flip] = next
      way.push({ at: this.at(k, flip), metres: 0, part: flip ? this.twin(k)! : this.part[k], nodes: this.held.get(key(k, flip)) })
      next = this.before(k, flip)
    }
    way.reverse()
    for (let i = 1; i < way.length; i++) way[i].metres = way[i - 1].metres + Math.hypot(...way[i].at.map((v, c) => v - way[i - 1].at[c]))
    return way
  }

  /**
   * What reaches the heart or the neck only past some lymph nodes, or along some vessels: the share of every
   * vessel on that side whose lymph takes that way. `parts` are the nodes or vessels.
   */
  past(parts: number[], sides: Side[]): Map<number, number> {
    const { atlas } = this, { system } = atlas
    const asked = new Set(parts)
    const known = new Map<number, boolean>()
    const out = new Map<number, number>()
    const hit = (k: number, flip: boolean) => asked.has(flip ? this.twin(k)! : this.part[k]) || !!this.held.get(key(k, flip))?.some((i) => asked.has(i))
    const passes = (k: number, flip: boolean): boolean => {
      const seen: number[] = []
      let next: [number, boolean] | null = [k, flip], yes = false
      while (next) {
        const at = key(...next)
        if (known.has(at)) {
          yes = known.get(at)!
          break
        }
        seen.push(at)
        if (seen.length > 6000) break
        if (hit(...next)) {
          yes = true
          break
        }
        next = this.before(...next)
      }
      for (const at of seen) known.set(at, yes)
      return yes
    }
    const flows = new Set(parts.map((i) => system[i]))
    for (const [part, ends] of this.first) {
      const raw = atlas.man.parts[part]
      if (!flows.has(system[part])) continue
      for (const flip of raw.x === undefined ? [false] : [false, true]) {
        const id = flip ? raw.x! : part, side = atlas.sideOf[id]
        if (side && !sides.includes(side === 1 ? 'l' : 'r')) continue
        let all = 0, some = 0
        for (let i = 0; i < ends.length; i += 2) for (let k = ends[i]; k < ends[i + 1]; k++) {
          const a = this.at(k, flip), length = Math.hypot(...this.at(k + 1, flip).map((v, c) => v - a[c]))
          all += length
          if (passes(k, flip)) some += length
        }
        if (some) out.set(id, some / all)
      }
    }
    return out
  }
}
