// The joints and the ways each one moves: the turn, how far it goes, and the muscles behind it.
//
// Angles are degrees from the clinical zero position: standing, palms forward. Ranges are those of a
// healthy adult (American Academy of Orthopaedic Surgeons), kept within what the rig can do.
import type { Atlas, Entity, Side } from '../body/atlas.ts'
import { MOVEMENTS, type Weights } from './library.ts'
import { arm, place, reach, spelled, type Pose } from './pose.ts'
import { cast, type Part } from './run.ts'

/** One direction of a way: its clinical name, how far it goes, and the movement whose muscles drive it */
export interface Turn {
  name: string
  to: number
  by: string | Weights
}

export interface Way {
  /** what anyone would call it */
  name: string
  up: Turn
  /** the opposite direction. Where the joint stops at zero, `to` is 0 and this is the way back. */
  down?: Turn
  /** rig angle whose axis is shown, without its side */
  angle: string
  pose(v: number): Pose
  /** the value of this way in the present pose, where it is not simply `angle` */
  read?(at: (angle: string) => number): number
  /** bone that shows where the moving part points */
  tip?: string
  /** where to watch from, in degrees, for the left side */
  view: [yaw: number, pitch: number]
  /** bones to keep in view */
  frame: string[]
  /** a share of a movement rather than an angle */
  share?: boolean
}

export interface Joint {
  id: string
  /** follows "at" */
  name: string
  /** names, or groups, of the structures that belong to it */
  parts: RegExp
  ways: Way[]
}

/** A way that is one angle of the rig on top of a starting pose */
const plain = (angle: string, base: Pose = {}) => ({ angle, pose: (v: number): Pose => ({ ...base, [angle]: v }) })

/** A way whose far end is a whole movement, and whose other end goes `low` of that beyond the resting place */
const about = (angle: string, low: number) => ({
  angle, share: true,
  pose: (v: number): Pose => ({ [angle]: v < 0 ? v * low : v }),
  read: (at: (angle: string) => number) => at(angle) / (at(angle) < 0 ? low : 1),
})

const RIB = /^(First|Second|Third|Fourth|Fifth|Sixth|Seventh|Eighth|Ninth|Tenth|Eleventh|Twelfth) rib$/

const ankle: Way = {
  name: 'Point and lift', ...plain('ankle.dorsiflex'), tip: 'Third metatarsal bone', view: [64, 4], frame: ['Tibia', 'Calcaneus', 'Distal phalanx of first finger of foot'],
  up: { name: 'Dorsiflexion', to: 24, by: 'foot-up' }, down: { name: 'Plantar flexion', to: -48, by: 'heel-raise' },
}
const subtalar: Way = {
  name: 'Tilt', ...plain('foot.invert'), tip: 'Fifth metatarsal bone', view: [22, 8], frame: ['Tibia', 'Calcaneus', 'Distal phalanx of first finger of foot'],
  up: { name: 'Inversion', to: 32, by: 'sole-in' }, down: { name: 'Eversion', to: -18, by: 'sole-out' },
}

const FINGER = ['index finger', 'middle finger', 'ring finger', 'little finger']
const NTH = ['second', 'third', 'fourth', 'fifth']
// The hand is held out in front, clear of the body, and turned so that nothing hides what moves
const THUMB_UP: Pose = { 'elbow.flex': 90, 'forearm.pronate': 84 }
const PALM_UP: Pose = { 'elbow.flex': 90, 'forearm.pronate': 6 }
const PALM_DOWN: Pose = { 'elbow.flex': 90, 'forearm.pronate': 156 }
const ABOVE: [number, number] = [82, 50]
const BESIDE: [number, number] = [82, 8]
const HAND = ['Third metacarpal bone', 'Distal phalanx of third finger of hand', 'Distal phalanx of first finger of hand', 'Capitate bone']

/** The knuckles and finger joints of some fingers, 2 to 5 */
const fingers = (which: number[]): Way[] => {
  const all = (joint: string, v: number): Pose => Object.fromEntries(which.map((k) => [`finger${k}.${joint}`, v]))
  const k = which.length > 1 ? 3 : which[0]
  const n = NTH[k - 2]
  const [hand, view]: [Pose, [number, number]] = k > 3 ? [PALM_DOWN, [78, 14]] : [THUMB_UP, ABOVE]
  return [
    {
      name: 'Knuckle', angle: `finger${k}.mcp`, pose: (v) => ({ ...hand, ...all('mcp', v) }), tip: `Proximal phalanx of ${n} finger of hand`, view, frame: HAND,
      up: { name: 'Flexion', to: 88, by: 'knuckles' }, down: { name: 'Extension', to: -22, by: 'open-hand' },
    },
    {
      name: 'Finger', angle: `finger${k}.ip`, pose: (v) => ({ ...hand, ...all('ip', v) }), tip: `Middle phalanx of ${n} finger of hand`, view, frame: HAND,
      up: { name: 'Flexion', to: 100, by: 'fist' }, down: { name: 'Extension', to: 0, by: 'open-hand' },
    },
  ]
}

const TRUNK = ['Hip bone', 'Manubrium of sternum', 'Frontal bone', 'Scapula']
const HEAD = ['Frontal bone', 'Mandible', 'Occipital bone', 'Manubrium of sternum']
const ARM = ['Scapula', 'Clavicle', 'Humerus', 'Ulna', 'Third metacarpal bone']
const GIRDLE = ['Scapula', 'Clavicle', 'Humerus', 'Manubrium of sternum']
const FOREARM = ['Ulna', 'Radius', 'Third metacarpal bone', 'Distal phalanx of third finger of hand']
const LEG = ['Hip bone', 'Femur', 'Tibia', 'Calcaneus']
const KNEE = ['Femur', 'Tibia', 'Calcaneus']

export const JOINTS: Joint[] = [
  {
    id: 'jaw', name: 'the jaw joint', parts: /^Mandible$|^Lower (medial|lateral|canine|first|second)|temporomandibular|mandibular ligament/i, ways: [
      {
        name: 'Open', angle: 'jaw.open', pose: (v) => ({ 'jaw.open': v, 'jaw.glide': v / 27 }), tip: 'Mandible', view: [62, 2], frame: ['Frontal bone', 'Mandible', 'Hyoid bone'],
        up: { name: 'Opening', to: 27, by: 'open-mouth' }, down: { name: 'Closing', to: 0, by: 'bite' },
      },
    ],
  },
  {
    id: 'throat', name: 'the throat', parts: /^Hyoid bone$|^(Thyroid|Cricoid) cartilage$|thyrohyoid|^Stylohyoid ligament$|^Laryngeal cartilages$|laryngeal joints|joints of larynx/i, ways: [
      {
        name: 'Rise and sink', ...about('swallow', 0.3), view: [64, -2], frame: ['Mandible', 'Hyoid bone', 'Manubrium of sternum'],
        up: { name: 'Swallowing', to: 1, by: 'swallow' }, down: { name: 'Sinking', to: -1, by: 'voice-low' },
      },
    ],
  },
  {
    id: 'neck', name: 'the neck', parts: /^(Atlas|Axis) \(|^Vertebra C|^Cervical vertebrae$|^Occipital bone$|^(Bones of cranium|Cranium|Extracranial bones of head)$|disc C\d|nuchal|atlanto|of atlas\b|^(Alar|Apical) ligament/i, ways: [
      { name: 'Nod', ...plain('neck.flex'), tip: 'Frontal bone', view: [66, 4], frame: HEAD, up: { name: 'Flexion', to: 50, by: 'nod' }, down: { name: 'Extension', to: -60, by: 'look-up' } },
      { name: 'Tilt', ...plain('neck.side'), tip: 'Parietal bone', view: [14, 4], frame: HEAD, up: { name: 'Tilt to the left', to: 45, by: 'tilt-head' }, down: { name: 'Tilt to the right', to: -45, by: 'tilt-head' } },
      { name: 'Turn', ...plain('neck.turn'), tip: 'Nasal bone', view: [18, 34], frame: HEAD, up: { name: 'Rotation to the left', to: 75, by: 'turn-head' }, down: { name: 'Rotation to the right', to: -75, by: 'turn-head' } },
    ],
  },
  {
    id: 'ribs', name: 'the ribs', parts: new RegExp(`${RIB.source}|^Costal cartilage|^Body of sternum$|^Xiphoid process$|^Sternum$|^True ribs|^False ribs|^Ribs$|^(Bones of thorax|Thoracic skeleton)$|^Floating ribs$|costovertebral|costotransverse|head of rib|joints of thorax|^Thoracic joints$|intercostal membrane`, 'i'), ways: [
      {
        name: 'Breathe', ...about('breathe', 0.35), view: [48, 8], frame: ['Manubrium of sternum', 'Tenth rib', 'Vertebra T1', 'Vertebra L1'],
        up: { name: 'Breathing in', to: 1, by: 'breathe-in' }, down: { name: 'Breathing out hard', to: -1, by: 'breathe-out' },
      },
    ],
  },
  {
    id: 'spine', name: 'the spine', parts: /^Vertebra [TL]|^(Thoracic|Lumbar) vertebrae$|^Vertebral column$|^Sacrum$|^Coccyx$|^Iliolumbar ligament$|joints of vertebral column|intervertebral symphysis|zygapophysial/i, ways: [
      { name: 'Bend', ...plain('trunk.flex'), tip: 'Manubrium of sternum', view: [68, 2], frame: TRUNK, up: { name: 'Flexion', to: 78, by: 'curl-up' }, down: { name: 'Extension', to: -28, by: 'straighten-back' } },
      { name: 'Lean', ...plain('trunk.side'), tip: 'Manubrium of sternum', view: [14, 4], frame: TRUNK, up: { name: 'Lean to the left', to: 34, by: 'side-bend' }, down: { name: 'Lean to the right', to: -34, by: 'side-bend' } },
      { name: 'Twist', ...plain('trunk.turn'), tip: 'Body of sternum', view: [20, 30], frame: TRUNK, up: { name: 'Rotation to the left', to: 40, by: 'twist' }, down: { name: 'Rotation to the right', to: -40, by: 'twist' } },
    ],
  },
  {
    id: 'girdle', name: 'the shoulder girdle', parts: /^Clavicle$|^Scapula$|^Manubrium of sternum$|sternoclavicular|acromioclavicular|of pectoral girdle/i, ways: [
      {
        name: 'Lift', angle: 'clavicle.lift', pose: (v) => ({ 'clavicle.lift': v, 'scapula.up': -0.19 * v, 'shoulder.out': v > 0 ? -0.28 * v : 0 }), tip: 'Clavicle', view: [12, 6], frame: GIRDLE,
        up: { name: 'Elevation', to: 26, by: 'shrug' }, down: { name: 'Depression', to: -9, by: 'press-down' },
      },
      {
        name: 'Slide', angle: 'clavicle.forward', pose: (v) => ({ 'clavicle.forward': v, 'scapula.in': (v > 0 ? -0.2 : 0.75) * v }), tip: 'Clavicle', view: [24, 38], frame: GIRDLE,
        up: { name: 'Protraction', to: 22, by: 'reach' }, down: { name: 'Retraction', to: -18, by: 'squeeze-back' },
      },
      {
        // The shoulder blade turns up by a little under a quarter of the angle the arm is raised by
        name: 'Turn', angle: 'scapula.up', pose: (v) => arm(v / 0.23), tip: 'Scapula', view: [168, 6], frame: [...GIRDLE, 'Ulna'],
        up: { name: 'Upward rotation', to: 36, by: 'raise-side' }, down: { name: 'Downward rotation', to: 0, by: 'pull-down' },
      },
    ],
  },
  {
    id: 'shoulder', name: 'the shoulder joint', parts: /^Humerus$|^(Bones|Joints) of (free part of |free )?upper limb$|glenohumeral|glenoid labrum|coracohumeral|transverse humeral/i, ways: [
      { name: 'Out', angle: 'shoulder.out', pose: arm, read: (at) => at('shoulder.out') / 0.69, tip: 'Humerus', view: [20, 6], frame: ARM, up: { name: 'Abduction', to: 158, by: 'raise-side' }, down: { name: 'Adduction', to: 0, by: 'pull-down' } },
      {
        name: 'Forward', angle: 'shoulder.forward', tip: 'Humerus', view: [66, 6], frame: ARM,
        pose: (v) => (v > 0 ? reach(v) : { 'shoulder.forward': v, 'scapula.tilt': v / 6, 'clavicle.forward': 0.19 * v, 'scapula.in': 0.2 * v }),
        read: (at) => (at('shoulder.forward') > 0 ? at('shoulder.forward') / 0.84 : at('shoulder.forward')),
        up: { name: 'Flexion', to: 158, by: 'raise-front' }, down: { name: 'Extension', to: -48, by: 'draw-back' },
      },
      {
        name: 'Turn', ...plain('shoulder.twist', { 'elbow.flex': 90, 'forearm.pronate': 80 }), tip: 'Radius', view: [26, 34], frame: ARM,
        up: { name: 'Inward rotation', to: 66, by: 'turn-in' }, down: { name: 'Outward rotation', to: -62, by: 'turn-out' },
      },
    ],
  },
  {
    id: 'forearm', name: 'the forearm', parts: /^Radius$|radio-ulnar|oblique cord|interosseous membrane of forearm/i, ways: [
      {
        name: 'Turn', ...plain('forearm.pronate', { 'elbow.flex': 90 }), tip: 'First metacarpal bone', view: [34, 26], frame: ['Humerus', ...FOREARM],
        up: { name: 'Pronation', to: 156, by: 'palm-down' }, down: { name: 'Supination', to: 0, by: 'palm-up' },
      },
    ],
  },
  {
    id: 'elbow', name: 'the elbow', parts: /^Ulna$|elbow joint/i, ways: [
      { name: 'Bend', ...plain('elbow.flex'), tip: 'Radius', view: [62, 6], frame: ARM, up: { name: 'Flexion', to: 142, by: 'curl' }, down: { name: 'Extension', to: 0, by: 'straighten-elbow' } },
    ],
  },
  {
    id: 'thumb', name: 'the thumb', parts: /first finger of hand|^First metacarpal bone$/i, ways: [
      {
        name: 'Oppose', angle: 'thumb.palmar', pose: (v) => ({ ...PALM_UP, 'thumb.palmar': v, 'thumb.roll': 1.1 * v, 'thumb.flex': 0.8 * v, 'thumb.mcp': 0.76 * v, 'thumb.ip': 0.57 * v }), tip: 'First metacarpal bone', view: ABOVE, frame: HAND,
        up: { name: 'Opposition', to: 42, by: 'pinch' }, down: { name: 'Reposition', to: 0, by: 'open-hand' },
      },
      {
        name: 'Bend', angle: 'thumb.ip', pose: (v) => ({ ...PALM_UP, 'thumb.ip': v, 'thumb.mcp': 0.62 * v }), tip: 'Distal phalanx of first finger of hand', view: ABOVE, frame: HAND,
        up: { name: 'Flexion', to: 78, by: 'fist' }, down: { name: 'Extension', to: 0, by: 'open-hand' },
      },
    ],
  },
  ...NTH.map((n, i): Joint => ({ id: `finger-${i + 2}`, name: `the ${FINGER[i]}`, parts: new RegExp(`phalanx of ${n} finger of hand`, 'i'), ways: fingers([i + 2]) })),
  { id: 'fingers', name: 'the fingers', parts: /metacarpophalangeal|interphalangeal joints of hand|deep transverse metacarpal|^Phalanges of hand$/i, ways: fingers([2, 3, 4, 5]) },
  {
    id: 'wrist', name: 'the wrist', parts: /^(Scaphoid|Lunate|Triquetrum|Pisiform|Trapezium|Trapezoid|Capitate|Hamate) bone$|metacarpal bones?$|^Carpal bones$|^Bones of hand$|radiocarpal|^(Intercarpal|Carpometacarpal|Intermetacarpal) joints$|joints of hand/i, ways: [
      { name: 'Bend', ...plain('wrist.flex', PALM_UP), tip: 'Third metacarpal bone', view: BESIDE, frame: FOREARM, up: { name: 'Flexion', to: 74, by: 'wrist-bend' }, down: { name: 'Extension', to: -68, by: 'wrist-back' } },
      { name: 'Tilt', ...plain('wrist.radial', THUMB_UP), tip: 'Third metacarpal bone', view: BESIDE, frame: FOREARM, up: { name: 'Toward the thumb', to: 20, by: 'wrist-thumbward' }, down: { name: 'Toward the little finger', to: -30, by: 'wrist-outward' } },
    ],
  },
  {
    id: 'hip', name: 'the hip joint', parts: /^Femur$|^Hip bone$|^(Bones|Joints) of (free part of |free )?lower limb$|hip joint/i, ways: [
      {
        name: 'Swing', angle: 'hip.flex', pose: (v): Pose => (v > 0 ? { 'hip.flex': v, 'knee.flex': v, 'ankle.dorsiflex': 0.04 * v } : { 'hip.flex': v }), tip: 'Femur', view: [66, 4], frame: LEG,
        up: { name: 'Flexion', to: 118, by: 'knee-lift' }, down: { name: 'Extension', to: -24, by: 'kick-back' },
      },
      {
        // The leg passes in front of the other one
        name: 'Sideways', angle: 'hip.out', pose: (v): Pose => (v < 0 ? { 'hip.out': v, 'hip.flex': -v } : { 'hip.out': v }), tip: 'Femur', view: [16, 4], frame: LEG,
        up: { name: 'Abduction', to: 45, by: 'leg-out' }, down: { name: 'Adduction', to: -20, by: 'leg-in' },
      },
      { name: 'Turn', ...plain('hip.twist'), tip: 'Third metatarsal bone', view: [28, 26], frame: LEG, up: { name: 'Inward rotation', to: 38, by: 'thigh-in' }, down: { name: 'Outward rotation', to: -43, by: 'thigh-out' } },
    ],
  },
  {
    id: 'knee', name: 'the knee', parts: /^Tibia$|^Fibula$|^Patella$|knee joint|superior tibiofibular|interosseous membrane of leg/i, ways: [
      { name: 'Bend', ...plain('knee.flex'), tip: 'Tibia', view: [64, 4], frame: KNEE, up: { name: 'Flexion', to: 140, by: 'knee-bend' }, down: { name: 'Extension', to: 0, by: 'knee-straight' } },
      {
        // Only a bent knee can turn: straight, its ligaments lock it
        name: 'Turn', ...plain('knee.twist', { 'hip.flex': 84, 'knee.flex': 90 }), tip: 'Third metatarsal bone', view: [30, 24], frame: ['Femur', 'Tibia', 'Calcaneus', 'Distal phalanx of first finger of foot'],
        up: { name: 'Inward rotation', to: 25, by: { Popliteus: 0.6, Semitendinosus: 0.5, Semimembranosus: 0.5, Sartorius: 0.3, Gracilis: 0.3 } }, down: { name: 'Outward rotation', to: -25, by: { 'Biceps femoris': 0.6 } },
      },
    ],
  },
  {
    id: 'toes', name: 'the toes', parts: /phalanx of \w+ finger of foot|^Phalanges of foot$|metatarsophalangeal|interphalangeal joints of foot|^Sesamoid bones of foot$/i, ways: [
      {
        name: 'Curl and lift', angle: 'toe1.flex', pose: (v) => ({ 'toe1.flex': v, 'toes.flex': v, ...(v > 0 ? { 'toes.curl': v, 'toe1.curl': v } : {}) }), tip: 'Proximal phalanx of first finger of foot', view: [-62, 6],
        frame: ['Calcaneus', 'Distal phalanx of first finger of foot', 'Talus'], up: { name: 'Flexion', to: 38, by: 'toe-curl' }, down: { name: 'Extension', to: -55, by: 'toe-lift' },
      },
    ],
  },
  { id: 'ankle', name: 'the ankle', parts: /^Talus$|ankle joint|collateral ligament of ankle|tibiofibular/i, ways: [ankle, subtalar] },
  { id: 'foot', name: 'the foot', parts: /^(Calcaneus|Navicular bone|Cuboid bone)$|cuneiform bone$|metatarsal bones?$|^Tarsal bones$|^Bones of foot$|^(Intertarsal|Tarsometatarsal|Intermetatarsal) joints$|joints of foot/i, ways: [subtalar, ankle] },
]

const found = new WeakMap<Entity, Joint | null>()

/** The joint a bone moves at, or a ligament or capsule belongs to */
export function jointOf(atlas: Atlas, e: Entity): Joint | null {
  if (e.kind !== 'Bone' && e.kind !== 'Joint') return null
  if (!found.has(e)) {
    const path = atlas.man.groups[atlas.raw(e.left[0]).g] ?? []
    // Its own name first, then the groups it is part of, nearest first
    const names = [e.name, ...path.slice(e.group ? path.indexOf(e.name) + 1 : 0)]
    found.set(e, names.map((n) => JOINTS.find((j) => j.parts.test(n))).find(Boolean) ?? null)
  }
  return found.get(e)!
}

/** The way that a movement of the library is mostly about */
export function wayOf(movement: string): Way | undefined {
  // Later entries are the plainer ones: the arm before the shoulder blade, all fingers before one
  for (const j of JOINTS.toReversed()) for (const w of j.ways.toReversed()) if (w.up.by === movement || w.down?.by === movement) return w
}

/** How far the opposite direction goes: zero or below */
export const least = (w: Way) => w.down?.to ?? 0

/** The direction a joint has been taken in, and how far of the way */
export function turnAt(w: Way, v: number): { turn: Turn; share: number } {
  const turn = v < 0 && w.down ? w.down : w.up
  return { turn, share: turn.to ? v / turn.to : 0 }
}

/** Joints of the midline have no side of their own: below zero they turn to the right */
export const midline = (w: Way) => /^(neck|trunk|jaw|swallow|breathe)/.test(w.angle)

/** The side whose muscles do the work. The head and trunk are turned to the right by the mirror image of what turns them left. */
export const sideAt = (w: Way, v: number, side: Side): Side => (!midline(w) ? side : v < 0 && w.down?.by === w.up.by ? 'r' : 'l')

/** Muscles behind a turn, hardest worker first. The other side has a part only where the head or trunk moves. */
export function movers(w: Way, t: Turn, side: Side): Part[] {
  if (typeof t.by !== 'string') return Object.entries(t.by).map(([unit, weight]): Part => ({ unit, side, weight, role: 'work' }))
  return cast(MOVEMENTS.find((m) => m.id === t.by)!, side).filter((p) => p.role === 'work' && (midline(w) || p.side === side))
}

/** Joint angles, by engine name, with the joint taken to `v` */
export const bent = (w: Way, v: number, side: Side): Pose => place(spelled(w.pose(v)), 'one', midline(w) ? 'l' : side)

/** A joint left to play goes back and forth through all it can do; the place in that cycle, 0 to 1 */
export const swingAt = (w: Way, phase: number) => (w.up.to + least(w)) / 2 - ((w.up.to - least(w)) / 2) * Math.cos(phase * 2 * Math.PI)
export const swingOf = (w: Way, v: number) => Math.acos(Math.min(1, Math.max(-1, (w.up.to + least(w) - 2 * v) / (w.up.to - least(w))))) / (2 * Math.PI)
/** Seconds that takes */
export const swingTime = (w: Way) => (w.share ? 4.2 : 2.4 + (w.up.to - least(w)) / 58)
