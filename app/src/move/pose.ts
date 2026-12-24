// Poses are written as joint angles plus a few synergies: joints that move together, such as the
// shoulder blade, collar bone and arm when the arm is raised. Synergies blend by their own angle, so
// the rhythm between the joints holds all the way through a movement.

/**
 * Joint angles in degrees by name. No ending means the moving side, `.o` the other side. Synergy
 * inputs sit alongside them.
 */
export type Pose = Record<string, number>

const rad = Math.PI / 180

/**
 * Raising the arm in the plane of the shoulder blade. Of each degree about 0.7 comes from the
 * shoulder joint and 0.3 from the shoulder blade, with the collar bone lifting and rolling back
 * (Ludewig et al. 2009; McClure et al. 2001).
 */
const raise = (e: number): Pose => ({
  'clavicle.lift': 0.07 * e, 'clavicle.roll': 0.17 * e, 'clavicle.forward': -0.05 * e, 'scapula.up': 0.23 * e, 'scapula.tilt': 0.09 * e, 'scapula.in': -0.05 * e,
  'shoulder.out': 0.69 * e, 'shoulder.across': e < 90 ? (8 * e) / 90 : 8 + (30 * (e - 90)) / 68, 'shoulder.twist': -0.3 * e,
})

/** Raising the arm forward */
const flex = (e: number): Pose => ({
  'clavicle.lift': 0.05 * e, 'clavicle.roll': 0.15 * e, 'clavicle.forward': 0.04 * e, 'scapula.up': 0.17 * e, 'scapula.tilt': 0.09 * e, 'scapula.in': 0.05 * e,
  'shoulder.forward': 0.84 * e, 'shoulder.across': -0.02 * e,
})

/** Closing the hand: 0 open, 1 a tight fist */
const close = (k: number): Pose => {
  const p: Pose = { 'thumb.palmar': 30 * k, 'thumb.roll': 30 * k, 'thumb.flex': 22 * k, 'thumb.mcp': 36 * k, 'thumb.ip': 52 * k }
  for (let i = 2; i <= 5; i++) {
    p[`finger${i}.mcp`] = (70 + 4 * i) * k
    p[`finger${i}.ip`] = 96 * k
  }
  return p
}

/** Up on the balls of the feet by some degrees, toes flat */
const tiptoe = (a: number): Pose => ({ 'ankle.dorsiflex': -a, 'toe1.flex': -a, 'toes.flex': -a })

/**
 * Standing with bent legs and the soles flat. Angles are of the knee, the shin from upright, the
 * trunk from upright, and how far the feet point out.
 */
const stand = (knee: number, shin: number, lean: number, out: number): Pose => {
  const g = (knee - shin) * rad, o = out * rad
  const tilt = lean * 0.92
  return {
    'pelvis.tilt': tilt, 'trunk.flex': lean - tilt, 'neck.flex': -lean * 0.45,
    'hip.flex': tilt + Math.atan2(Math.sin(g) * Math.cos(o), Math.cos(g)) / rad,
    'hip.out': Math.asin(Math.sin(g) * Math.sin(o)) / rad,
    'hip.twist': -Math.asin(Math.sin(o) * Math.cos(g)) / rad,
    'knee.flex': knee, 'ankle.dorsiflex': shin,
  }
}

const SYNERGIES: Record<string, (v: number, all: Pose) => Pose> = {
  arm: raise,
  reach: flex,
  fist: close,
  toes: tiptoe,
  'stand.knee': (v, a) => stand(v, a['stand.shin'] ?? 0, a['stand.lean'] ?? 0, a['stand.out'] ?? 0),
}
const HIDDEN = new Set([...Object.keys(SYNERGIES), 'stand.shin', 'stand.lean', 'stand.out'])

export const arm = (degrees: number): Pose => ({ arm: degrees })
export const reach = (degrees: number): Pose => ({ reach: degrees })
export const fist = (k: number): Pose => ({ fist: k })
export const toes = (degrees: number): Pose => ({ toes: degrees })
/** Arms hanging straight down while the trunk leans forward */
export const hang = (degrees: number): Pose => ({ reach: degrees })
export const stance = (s: { knee: number; ankle: number; lean: number; out?: number }): Pose => ({
  'stand.knee': s.knee, 'stand.shin': s.ankle, 'stand.lean': s.lean, 'stand.out': s.out ?? 0,
})

const synergy = (p: Pose): Pose => {
  const out: Pose = {}
  for (const k in p) {
    const f = SYNERGIES[k]
    if (!f) continue
    const q = f(p[k], p)
    for (const d in q) out[d] = (out[d] ?? 0) + q[d]
  }
  return out
}

const mix = (a: number, b: number, k: number) => a + (b - a) * k

/** The pose a share `k` of the way between two others. Keeps synergy inputs for reading angles. */
export function between(from: Pose, to: Pose, k: number): Pose {
  const a = synergy(from), b = synergy(to)
  const inputs: Pose = {}
  const out: Pose = {}
  const keys = new Set([...Object.keys(from), ...Object.keys(to)])
  for (const d of keys) if (HIDDEN.has(d)) inputs[d] = mix(from[d] ?? 0, to[d] ?? 0, k)
  Object.assign(out, synergy(inputs))
  // An angle given outright replaces what the synergy says at that end, and fades with it
  for (const d of keys) {
    if (HIDDEN.has(d)) continue
    const at = (p: Pose, s: Pose) => (d in p ? p[d] - (s[d] ?? 0) : 0)
    out[d] = (out[d] ?? 0) + mix(at(from, a), at(to, b), k)
  }
  return Object.assign(out, inputs)
}

/** A pose with its synergies written out as angles */
export const spelled = (p: Pose): Pose => between(p, p, 1)

/** Angles that load is judged by, in degrees from hanging straight down or standing upright */
export function angle(p: Pose, name: string): number {
  switch (name) {
    case 'raise': return Math.max(p.arm ?? 0, p.reach ?? 0)
    case 'shin': return (p['hip.flex'] ?? 0) - (p['knee.flex'] ?? 0)
    case 'thigh': return (p['stand.knee'] ?? 0) - (p['stand.shin'] ?? 0)
    case 'lean': return p['stand.lean'] ?? 0
    default: return p[name] ?? 0
  }
}

/** Midline angles that point to one side, and so change sign for the other */
const TURNING = new Set(['neck.side', 'neck.turn', 'trunk.side', 'trunk.turn', 'pelvis.side', 'pelvis.turn', 'pelvis.left'])
const MIDLINE = /^(neck|trunk|pelvis|jaw)\.|^(swallow|breathe)$/

/** Joint names with their side, ready for the engine */
export function place(p: Pose, sides: 'one' | 'both' | 'whole', side: 'l' | 'r'): Pose {
  const out: Pose = {}
  for (const d in p) {
    if (HIDDEN.has(d)) continue
    if (d.endsWith('.l') || d.endsWith('.r')) out[d] = p[d]
    else if (d.endsWith('.o')) out[`${d.slice(0, -2)}.${side === 'l' ? 'r' : 'l'}`] = p[d]
    else if (MIDLINE.test(d)) out[d] = side === 'r' && TURNING.has(d) ? -p[d] : p[d]
    else if (sides === 'one') out[`${d}.${side}`] = p[d]
    else {
      out[`${d}.l`] = p[d]
      out[`${d}.r`] = p[d]
    }
  }
  return out
}

// ---- Walking ----

/** Smooth closed curve through [share of cycle, value] points */
const loop = (pts: [number, number][]) => {
  const n = pts.length
  const at = (i: number): [number, number] => {
    const w = Math.floor(i / n)
    const p = pts[i - w * n]
    return [p[0] + w, p[1]]
  }
  // Slopes as in Fritsch and Carlson's monotone cubic, so the curve never overshoots its points
  const slope = pts.map((_, i) => {
    const [a, b, c] = [at(i - 1), at(i), at(i + 1)]
    const l = (b[1] - a[1]) / (b[0] - a[0]), r = (c[1] - b[1]) / (c[0] - b[0])
    return l * r <= 0 ? 0 : (2 * l * r) / (l + r)
  })
  return (t: number) => {
    t -= Math.floor(t)
    let i = pts.findIndex((p) => p[0] > t)
    i = i < 0 ? n - 1 : i - 1
    const [a, b] = [at(i), at(i + 1)]
    const h = b[0] - a[0]
    const s = (t < a[0] ? t + 1 - a[0] : t - a[0]) / h
    const m0 = slope[((i % n) + n) % n] * h, m1 = slope[(i + 1 + n) % n] * h
    const s2 = s * s, s3 = s2 * s
    return (2 * s3 - 3 * s2 + 1) * a[1] + (s3 - 2 * s2 + s) * m0 + (3 * s2 - 2 * s3) * b[1] + (s3 - s2) * m1
  }
}

// Joint angles over one stride from heel strike, after Perry & Burnfield, "Gait Analysis" (2010)
const GAIT = {
  hip: loop([[0, 26], [0.08, 24], [0.2, 13], [0.35, -2], [0.5, -13], [0.6, -6], [0.7, 13], [0.82, 27], [0.9, 29]]),
  knee: loop([[0, 4], [0.07, 13], [0.14, 18], [0.25, 11], [0.38, 5], [0.48, 11], [0.56, 27], [0.64, 48], [0.72, 60], [0.8, 48], [0.9, 13], [0.96, 3]]),
  ankle: loop([[0, 0], [0.06, -6], [0.14, -1], [0.25, 5], [0.4, 9], [0.47, 9], [0.54, -3], [0.62, -19], [0.7, -10], [0.8, 0], [0.9, 2]]),
  toe: loop([[0, -12], [0.08, 0], [0.35, 0], [0.47, -20], [0.57, -36], [0.64, -14], [0.74, 0], [0.9, -8]]),
  drop: loop([[0.02, 0], [0.12, 4], [0.3, 2], [0.48, 0], [0.62, -4], [0.8, -2]]),
  swing: loop([[0, -20], [0.25, 0], [0.5, 22], [0.75, 2]]),
  elbow: loop([[0, 14], [0.5, 38]]),
}

/** The whole body at a point in the stride of the left leg */
export function walk(t: number): Pose {
  const p: Pose = {}
  const drop = GAIT.drop(t)
  const turn = -5 * Math.cos(2 * Math.PI * t)
  p['pelvis.side'] = -drop
  p['pelvis.turn'] = turn
  p['trunk.side'] = drop
  p['trunk.turn'] = -turn * 2.4
  p['neck.turn'] = turn * 1.4
  p['trunk.flex'] = 3
  for (const [s, o, m] of [['l', 0, 1], ['r', 0.5, -1]] as const) {
    const u = t + o
    p[`hip.flex.${s}`] = GAIT.hip(u)
    p[`hip.out.${s}`] = -drop * m
    p[`hip.twist.${s}`] = turn * m
    p[`knee.flex.${s}`] = GAIT.knee(u)
    p[`ankle.dorsiflex.${s}`] = GAIT.ankle(u)
    p[`toe1.flex.${s}`] = GAIT.toe(u)
    p[`toes.flex.${s}`] = GAIT.toe(u)
    p[`shoulder.forward.${s}`] = GAIT.swing(u)
    p[`elbow.flex.${s}`] = GAIT.elbow(u)
    p[`forearm.pronate.${s}`] = 70
    for (let i = 2; i <= 5; i++) {
      p[`finger${i}.mcp.${s}`] = 22
      p[`finger${i}.ip.${s}`] = 30
    }
    p[`thumb.palmar.${s}`] = 12
  }
  return p
}
