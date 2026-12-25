// The second body, for what is worked out on the page rather than on the graphics chip. The atlas has every
// place as it is in the man, and what only a woman has as it is in her. Two smooth fields say where a place of
// his lies in her: one for all inside, one for the skin. `crates/engine/src/shape.rs` does the same sums.

export type Vec = [number, number, number]

/** How the fields are stored: nodes along each axis, the box they fill, the size of a step, and the even stretch that was taken out of each */
export interface ShapeFile { file: string; bytes: number; n: Vec; lo: Vec; hi: Vec; step: number; even: [number, number][][] }

/** Nodes this far apart come first */
const FAR = 16

/** Fills `v` in the order in which the nodes are stored, each from its neighbours; see `crates/engine/src/grid.rs` */
function walk([nx, ny, nz]: Vec, v: Int32Array, next: () => number) {
  const row = [ny * nz, nz, 1]
  for (let x = 0; x < nx; x += FAR) for (let y = 0; y < ny; y += FAR) for (let z = 0; z < nz; z += FAR) {
    const i = x * row[0] + y * row[1] + z
    v[i] = (z ? v[i - FAR] : y ? v[i - FAR * row[1]] : x ? v[i - FAR * row[0]] : 0) + next()
  }
  const n = [nx, ny, nz]
  for (let far = FAR; far > 1; far /= 2) {
    const near = far / 2
    for (let axis = 0; axis < 3; axis++) {
      const step = [0, 1, 2].map((a) => (a < axis ? near : far)), from = [0, 1, 2].map((a) => (a === axis ? near : 0)), to = near * row[axis], end = n[axis]
      for (let x = from[0]; x < nx; x += step[0]) for (let y = from[1]; y < ny; y += step[1]) for (let z = from[2]; z < nz; z += step[2]) {
        const i = x * row[0] + y * row[1] + z, c = axis === 0 ? x : axis === 1 ? y : z, a = v[i - to]
        const guess = c + near >= end ? a : c >= 3 * near && c + 3 * near < end ? (9 * (a + v[i + to]) - v[i - 3 * to] - v[i + 3 * to] + 8) >> 4 : (a + v[i + to] + 1) >> 1
        v[i] = guess + next()
      }
    }
  }
}

export class Shape {
  private is: ShapeFile
  /** for each field, how far along each axis: inside, then the skin */
  private d: Int32Array[][]

  /** `bytes`: the file once unpacked */
  constructor(is: ShapeFile, bytes: Uint8Array) {
    this.is = is
    const all = is.n[0] * is.n[1] * is.n[2], half = all * 6
    let at = 0
    const next = () => {
      const u = bytes[at] | (bytes[half + at] << 8)
      at++
      return (u >> 1) ^ -(u & 1)
    }
    this.d = [0, 1].map(() => [0, 1, 2].map(() => {
      const v = new Int32Array(all)
      walk(is.n, v, next)
      return v
    }))
  }

  private shift(p: Vec, field: 0 | 1): Vec {
    const { n, lo, hi, step, even } = this.is, [, ny, nz] = n
    const q = [Math.abs(p[0]), p[1], p[2]]
    const g = q.map((x, k) => Math.min(n[k] - 1.001, Math.max(0, ((x - lo[k]) * (n[k] - 1)) / (hi[k] - lo[k]))))
    const i = g.map(Math.floor), f = g.map((x, k) => x - i[k]), first = (i[0] * ny + i[1]) * nz + i[2]
    return [0, 1, 2].map((k) => {
      const v = this.d[field][k]
      let sum = 0
      for (let c = 0; c < 8; c++) sum += v[first + (c >> 2) * ny * nz + ((c >> 1) & 1) * nz + (c & 1)] * (c >> 2 ? f[0] : 1 - f[0]) * ((c >> 1) & 1 ? f[1] : 1 - f[1]) * (c & 1 ? f[2] : 1 - f[2])
      const s = sum * step + q[k] * even[field][k][0] + even[field][k][1]
      return k === 0 && p[0] < 0 ? -s : s
    }) as Vec
  }

  /** Where a place of the man's body lies in the woman's. `skin`: how much it goes with the skin rather than with what lies inside */
  at(p: Vec, skin = 0): Vec {
    const a = skin < 1 ? this.shift(p, 0) : null, b = skin > 0 ? this.shift(p, 1) : null
    return p.map((x, k) => x + (a && b ? a[k] + (b[k] - a[k]) * skin : (a ?? b)![k])) as Vec
  }
}
