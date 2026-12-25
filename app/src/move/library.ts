// The movements the body can perform: where each joint goes, and which muscles do the work.
//
// Joint paths are in degrees and follow the clinical zero position (standing, palms forward).
// Weights are the share of a muscle's maximum it is asked for at the hardest point of a heavy
// repetition, set from published electromyography and standard kinesiology texts. They are
// teaching estimates, not measurements of a person.
import { arm, fist, hang, reach, stance, toes, walk, type Pose } from './pose.ts'

/** Side of the body for one-sided work: `l` is the moving side, `r` the other */
export type Weights = Record<string, number>
/** Centre, half-width (both as a share of the cycle) and height of a burst of activity */
export type Bursts = [number, number, number][]

export interface Movement {
  id: string
  name: string
  /** other words people use for it */
  also?: string
  region: Region
  say: string
  /** `one` moves the chosen side; `both` moves both; `whole` is not a matter of sides */
  sides: 'one' | 'both' | 'whole'
  from?: Pose
  to?: Pose
  /** Joint curves over a repeating cycle, instead of `from` and `to` */
  cycle?: (t: number) => Pose
  seconds?: number
  /** Keep the feet on the floor: 1 by the ankles, 2 by the balls of the feet, 3 by the lowest point */
  feet?: 1 | 2 | 3
  /** Muscles that work, at the hardest point */
  work: Weights
  /** For one-sided or turning movements: muscles that work on the opposite side */
  across?: Weights
  /** Muscles that let go and lengthen */
  yield?: string[]
  /** Bursts that replace the common effort curve for some muscles */
  timing?: Record<string, Bursts>
  /** How the load on the main joint changes: with the sine of a joint angle, with range, or not at all */
  load: { sine: string; plus?: number } | 'range' | 'steady'
  /** What supplies the resistance, in words */
  against: string
  view: [yaw: number, pitch: number]
  frame: string[]
}

export type Region = 'Neck' | 'Shoulder blade' | 'Shoulder' | 'Elbow and forearm' | 'Wrist and hand' | 'Trunk and breathing' | 'Hip' | 'Knee' | 'Ankle and foot' | 'Jaw and throat' | 'Whole body'
export const REGIONS: Region[] = ['Whole body', 'Neck', 'Shoulder blade', 'Shoulder', 'Elbow and forearm', 'Wrist and hand', 'Trunk and breathing', 'Hip', 'Knee', 'Ankle and foot', 'Jaw and throat']

const HEAD = ['Frontal bone', 'Mandible', 'Occipital bone', 'Scapula', 'Manubrium of sternum']
const GIRDLE = ['Scapula', 'Clavicle', 'Humerus', 'Mandible', 'Vertebra T9']
const ARM = ['Scapula', 'Clavicle', 'Humerus', 'Ulna', 'Third metacarpal bone', 'Distal phalanx of third finger of hand']
const ELBOW = ['Scapula', 'Humerus', 'Ulna', 'Radius', 'Third metacarpal bone', 'Distal phalanx of third finger of hand']
const FOREARM = ['Ulna', 'Radius', 'Third metacarpal bone', 'Distal phalanx of third finger of hand']
const HAND = ['Radius', 'Third metacarpal bone', 'Distal phalanx of third finger of hand', 'Distal phalanx of first finger of hand']
const TRUNK = ['Hip bone', 'Manubrium of sternum', 'Frontal bone', 'Scapula', 'Femur']
const CHEST = ['Hip bone', 'Manubrium of sternum', 'Scapula', 'Hyoid bone']
const HIPS = ['Hip bone', 'Femur', 'Tibia', 'Vertebra L1']
const LEG = ['Hip bone', 'Femur', 'Tibia', 'Calcaneus', 'Distal phalanx of first finger of foot']
const FOOT = ['Tibia', 'Calcaneus', 'Distal phalanx of first finger of foot']
const CALF = ['Femur', 'Tibia', 'Calcaneus', 'Distal phalanx of first finger of foot']
const FACE = ['Frontal bone', 'Mandible', 'Hyoid bone', 'Occipital bone']
const ALL = ['Frontal bone', 'Hip bone', 'Scapula', 'Tibia', 'Calcaneus', 'Distal phalanx of first finger of foot', 'Distal phalanx of third finger of hand']

const GRIP: Weights = { 'Flexor digitorum profundus': 0.5, 'Flexor digitorum superficialis': 0.45 }

export const MOVEMENTS: Movement[] = [
  // ---- Neck ----
  {
    id: 'nod', name: 'Lift the head forward', also: 'neck flexion chin to chest', region: 'Neck', sides: 'both', say: 'Bring the chin toward the chest, as when you lift your head off a pillow.',
    to: { 'neck.flex': 44 }, load: 'steady', against: 'the weight of the head', view: [62, 4], frame: HEAD,
    work: { Sternocleidomastoid: 1, 'Longus colli': 0.8, 'Longus capitis': 0.8, 'Scalenus anterior': 0.6, 'Rectus capitis anterior': 0.4 },
    yield: ['Splenius capitis', 'Semispinalis', 'Upper trapezius', 'Rectus capitis posterior major'],
  },
  {
    id: 'look-up', name: 'Tip the head back', also: 'neck extension look up', region: 'Neck', sides: 'both', say: 'Look up at the ceiling.',
    to: { 'neck.flex': -46 }, load: 'steady', against: 'the weight of the head', view: [140, 6], frame: HEAD,
    work: { 'Splenius capitis': 1, Semispinalis: 0.9, 'Splenius cervicis': 0.8, 'Upper trapezius': 0.6, 'Rectus capitis posterior major': 0.6, 'Rectus capitis posterior minor': 0.5, 'Obliquus capitis superior': 0.5, Longissimus: 0.4, 'Levator scapulae': 0.35 },
    yield: ['Longus colli', 'Longus capitis', 'Sternocleidomastoid', 'Sternohyoid'],
  },
  {
    id: 'turn-head', name: 'Turn the head', also: 'neck rotation look over the shoulder', region: 'Neck', sides: 'one', say: 'Look over one shoulder. The cord that stands out is the sternocleidomastoid of the other side.',
    to: { 'neck.turn': 66 }, load: 'range', against: 'the stretch of the other side', view: [-28, 8], frame: HEAD,
    work: { 'Splenius capitis': 0.85, 'Obliquus capitis inferior': 0.8, 'Splenius cervicis': 0.6, 'Rectus capitis posterior major': 0.5, 'Levator scapulae': 0.3 },
    across: { Sternocleidomastoid: 1, 'Upper trapezius': 0.4, Semispinalis: 0.35 },
    yield: [],
  },
  {
    id: 'tilt-head', name: 'Tilt the head', also: 'neck side bend lateral flexion ear to shoulder', region: 'Neck', sides: 'one', say: 'Bring the ear toward the shoulder.',
    to: { 'neck.side': 40 }, load: { sine: 'neck.side', plus: 30 }, against: 'the weight of the head', view: [160, 4], frame: HEAD,
    work: { 'Scalenus medius': 1, 'Scalenus anterior': 0.8, Sternocleidomastoid: 0.8, 'Levator scapulae': 0.75, 'Upper trapezius': 0.7, 'Scalenus posterior': 0.7, 'Splenius capitis': 0.6, 'Rectus capitis lateralis': 0.4 },
    yield: [],
  },
  // ---- Shoulder blade ----
  {
    id: 'shrug', name: 'Shrug', also: 'scapular elevation shoulder shrug', region: 'Shoulder blade', sides: 'both', say: 'Lift the shoulders toward the ears.',
    to: { 'clavicle.lift': 21, 'scapula.up': -4, 'shoulder.out': -6 }, load: 'range', against: 'a weight in each hand', view: [168, 6], frame: GIRDLE,
    work: { 'Upper trapezius': 1, 'Levator scapulae': 0.85, 'Rhomboid minor': 0.45, 'Rhomboid major': 0.4, ...GRIP },
    yield: ['Lower trapezius', 'Pectoralis minor', 'Latissimus dorsi', 'Subclavius'],
  },
  {
    id: 'squeeze-back', name: 'Draw the shoulder blades back', also: 'scapular retraction row', region: 'Shoulder blade', sides: 'both', say: 'Pull the shoulder blades together behind you.',
    from: { 'clavicle.forward': 12 }, to: { 'clavicle.forward': -13, 'scapula.in': -10 }, load: 'range', against: 'a cable or band', view: [172, 6], frame: GIRDLE,
    work: { 'Middle trapezius': 1, 'Rhomboid major': 0.85, 'Rhomboid minor': 0.8, 'Lower trapezius': 0.5, 'Rear deltoid': 0.25 },
    yield: ['Serratus anterior', 'Pectoralis minor', 'Lower pectoralis major'],
  },
  {
    id: 'reach', name: 'Reach forward', also: 'scapular protraction serratus punch', region: 'Shoulder blade', sides: 'both', say: 'Hold the arms out and push the hands farther forward without bending the elbows.',
    from: { ...reach(88), 'clavicle.forward': -12, 'scapula.in': -12 }, to: { ...reach(88), 'clavicle.forward': 21, 'scapula.in': -4 }, load: 'range', against: 'a cable or band', view: [98, 10], frame: ARM,
    work: { 'Serratus anterior': 1, 'Pectoralis minor': 0.6, 'Front deltoid': 0.5, 'Lower pectoralis major': 0.4, Infraspinatus: 0.3 },
    yield: ['Rhomboid major', 'Rhomboid minor', 'Middle trapezius'],
  },
  {
    id: 'press-down', name: 'Press the shoulders down', also: 'scapular depression dip', region: 'Shoulder blade', sides: 'both', say: 'Slide the shoulder blades down the back, as when you push up from the arms of a chair.',
    from: { 'clavicle.lift': 14 }, to: { 'clavicle.lift': -8 }, load: 'steady', against: 'body weight on the hands', view: [170, 6], frame: GIRDLE,
    work: { 'Lower trapezius': 1, 'Latissimus dorsi': 0.7, 'Pectoralis minor': 0.7, 'Lower pectoralis major': 0.5, 'Serratus anterior': 0.4, Subclavius: 0.4 },
    yield: ['Upper trapezius', 'Levator scapulae'],
  },
  // ---- Shoulder ----
  {
    id: 'raise-side', name: 'Raise the arm to the side', also: 'shoulder abduction lateral raise', region: 'Shoulder', sides: 'one', say: 'Lift the arm out and up. The shoulder blade turns one degree for every two at the shoulder joint.',
    from: arm(4), to: arm(158), load: { sine: 'raise' }, against: 'a weight in the hand', view: [158, 6], frame: ARM,
    work: { 'Middle deltoid': 1, Supraspinatus: 0.9, 'Serratus anterior': 0.75, 'Upper trapezius': 0.65, 'Lower trapezius': 0.6, 'Front deltoid': 0.5, Infraspinatus: 0.5, Subscapularis: 0.4, 'Teres minor': 0.35 },
    yield: ['Latissimus dorsi', 'Teres major', 'Lower pectoralis major', 'Pectoralis minor'],
  },
  {
    id: 'raise-front', name: 'Raise the arm forward', also: 'shoulder flexion front raise', region: 'Shoulder', sides: 'one', say: 'Lift the arm in front of you and overhead.',
    from: reach(2), to: reach(158), load: { sine: 'raise' }, against: 'a weight in the hand', view: [70, 6], frame: ARM,
    work: { 'Front deltoid': 1, 'Serratus anterior': 0.8, 'Upper pectoralis major': 0.7, Supraspinatus: 0.6, 'Lower trapezius': 0.45, Coracobrachialis: 0.5, Infraspinatus: 0.5, 'Upper trapezius': 0.4, 'Biceps brachii': 0.35 },
    yield: ['Latissimus dorsi', 'Teres major', 'Rear deltoid', 'Triceps, long head'],
  },
  {
    id: 'draw-back', name: 'Draw the arm back', also: 'shoulder extension', region: 'Shoulder', sides: 'one', say: 'Swing the arm behind you with the elbow straight.',
    from: reach(20), to: { 'shoulder.forward': -48, 'scapula.tilt': -8, 'clavicle.forward': -9, 'scapula.in': -10 }, load: 'range', against: 'a cable or band', view: [128, 6], frame: ARM,
    work: { 'Latissimus dorsi': 1, 'Rear deltoid': 0.9, 'Teres major': 0.8, 'Triceps, long head': 0.5, 'Middle trapezius': 0.35, 'Rhomboid major': 0.35 },
    yield: ['Front deltoid', 'Upper pectoralis major', 'Coracobrachialis', 'Biceps brachii'],
  },
  {
    id: 'pull-down', name: 'Pull down from overhead', also: 'pull-up lat pulldown chin-up', region: 'Shoulder', sides: 'both', say: 'Bring the hands from overhead to the chest, as in a pull-up.',
    from: { ...arm(162), 'forearm.pronate': 90, 'elbow.flex': 8, ...fist(0.9) }, to: { ...arm(30), 'shoulder.twist': -48, 'clavicle.lift': -4, 'clavicle.forward': -13, 'scapula.in': -14, 'elbow.flex': 134, 'forearm.pronate': 90, ...fist(0.9) }, load: 'steady', against: 'body weight or a cable', view: [168, 8], frame: ARM.concat('Hip bone'),
    work: { 'Latissimus dorsi': 1, 'Teres major': 0.8, 'Biceps brachii': 0.65, 'Lower trapezius': 0.6, 'Rhomboid major': 0.6, Brachialis: 0.6, 'Rear deltoid': 0.5, 'Middle trapezius': 0.5, 'Lower pectoralis major': 0.45, Brachioradialis: 0.45, Infraspinatus: 0.35, 'Triceps, long head': 0.25, ...GRIP },
    yield: ['Middle deltoid', 'Upper trapezius'],
  },
  {
    id: 'hug', name: 'Bring the arm across', also: 'horizontal adduction chest fly', region: 'Shoulder', sides: 'one', say: 'With the arm raised to shoulder height, swing it across the chest.',
    from: { ...arm(88), 'shoulder.across': -24 }, to: { ...arm(88), 'shoulder.across': 112, 'clavicle.forward': 16, 'scapula.in': -4 }, load: 'steady', against: 'a cable or band', view: [22, 14], frame: ARM.concat('Manubrium of sternum'),
    work: { 'Lower pectoralis major': 1, 'Upper pectoralis major': 1, 'Front deltoid': 0.75, Coracobrachialis: 0.5, 'Serratus anterior': 0.5, Subscapularis: 0.4, 'Biceps brachii': 0.25 },
    yield: ['Rear deltoid', 'Infraspinatus', 'Teres minor', 'Middle trapezius', 'Rhomboid major'],
  },
  {
    id: 'open-arms', name: 'Open the arms wide', also: 'horizontal abduction reverse fly', region: 'Shoulder', sides: 'both', say: 'From arms in front, sweep them out and back.',
    from: { ...arm(88), 'shoulder.across': 84, 'clavicle.forward': 10 }, to: { ...arm(88), 'shoulder.across': -18, 'clavicle.forward': -14, 'scapula.in': -15 }, load: 'range', against: 'a cable or band', view: [160, 14], frame: ARM,
    work: { 'Rear deltoid': 1, 'Middle trapezius': 0.85, 'Rhomboid major': 0.75, 'Rhomboid minor': 0.7, Infraspinatus: 0.65, 'Teres minor': 0.55, 'Middle deltoid': 0.5, 'Lower trapezius': 0.4 },
    yield: ['Upper pectoralis major', 'Lower pectoralis major', 'Front deltoid', 'Serratus anterior'],
  },
  {
    id: 'turn-out', name: 'Turn the arm outward', also: 'shoulder external rotation', region: 'Shoulder', sides: 'one', say: 'Elbow bent at your side, swing the hand away from the belly.',
    from: { 'elbow.flex': 90, 'forearm.pronate': 80, 'shoulder.twist': 55 }, to: { 'elbow.flex': 90, 'forearm.pronate': 80, 'shoulder.twist': -62, 'clavicle.forward': -6, 'scapula.in': -7 }, load: 'steady', against: 'a cable or band', view: [158, 12], frame: ELBOW.concat('Clavicle'),
    work: { Infraspinatus: 1, 'Teres minor': 0.85, 'Rear deltoid': 0.4, 'Rhomboid major': 0.25, 'Middle trapezius': 0.25, Supraspinatus: 0.2 },
    yield: ['Subscapularis', 'Lower pectoralis major', 'Teres major', 'Latissimus dorsi'],
  },
  {
    id: 'turn-in', name: 'Turn the arm inward', also: 'shoulder internal rotation', region: 'Shoulder', sides: 'one', say: 'Elbow bent at your side, swing the hand toward the belly.',
    from: { 'elbow.flex': 90, 'forearm.pronate': 80, 'shoulder.twist': -55 }, to: { 'elbow.flex': 90, 'forearm.pronate': 80, 'shoulder.twist': 66 }, load: 'steady', against: 'a cable or band', view: [24, 12], frame: ELBOW.concat('Clavicle'),
    work: { Subscapularis: 1, 'Lower pectoralis major': 0.6, 'Teres major': 0.6, 'Latissimus dorsi': 0.55, 'Upper pectoralis major': 0.45, 'Front deltoid': 0.3 },
    yield: ['Infraspinatus', 'Teres minor'],
  },
  {
    id: 'press-up', name: 'Press overhead', also: 'overhead press shoulder press', region: 'Shoulder', sides: 'both', say: 'Push a weight from the shoulders to straight above the head.',
    from: { ...arm(58), 'shoulder.twist': -80, 'elbow.flex': 132, 'forearm.pronate': 90, ...fist(0.9) }, to: { ...arm(168), 'elbow.flex': 6, 'forearm.pronate': 90, ...fist(0.9) }, load: 'steady', against: 'a weight in each hand', view: [24, 6], frame: ARM.concat('Hip bone'),
    work: { 'Front deltoid': 1, 'Middle deltoid': 0.9, 'Triceps, short heads': 0.85, 'Serratus anterior': 0.75, 'Triceps, long head': 0.65, 'Upper trapezius': 0.6, Supraspinatus: 0.6, 'Lower trapezius': 0.5, 'Upper pectoralis major': 0.45, Infraspinatus: 0.35, ...GRIP },
    yield: ['Latissimus dorsi', 'Biceps brachii', 'Teres major'],
  },
  {
    id: 'push', name: 'Push forward', also: 'push-up bench press chest press', region: 'Shoulder', sides: 'both', say: 'Straighten the arms in front of the chest, as in a push-up or a bench press.',
    from: { ...arm(66), 'shoulder.across': -26, 'shoulder.twist': 4, 'elbow.flex': 102, 'forearm.pronate': 120, 'wrist.flex': -30, 'clavicle.forward': -13, 'scapula.in': -14 }, to: { ...arm(84), 'shoulder.across': 78, 'elbow.flex': 6, 'forearm.pronate': 120, 'wrist.flex': -30, 'clavicle.forward': 14, 'scapula.in': -3 }, load: 'steady', against: 'body weight or a bar', view: [40, 16], frame: ARM.concat('Manubrium of sternum'),
    work: { 'Lower pectoralis major': 1, 'Upper pectoralis major': 0.85, 'Triceps, short heads': 0.85, 'Front deltoid': 0.8, 'Triceps, long head': 0.6, 'Serratus anterior': 0.6, Anconeus: 0.4, Coracobrachialis: 0.35, Subscapularis: 0.3 },
    yield: ['Rear deltoid', 'Middle trapezius', 'Rhomboid major', 'Biceps brachii'],
  },
  // ---- Elbow and forearm ----
  {
    id: 'curl', name: 'Bend the elbow', also: 'elbow flexion biceps curl', region: 'Elbow and forearm', sides: 'one', say: 'Lift the hand toward the shoulder with the palm up. It is hardest when the forearm is level.',
    from: { 'elbow.flex': 6, 'shoulder.forward': 4, ...fist(0.9) }, to: { 'elbow.flex': 138, 'shoulder.forward': 12, ...fist(0.9) }, load: { sine: 'elbow.flex' }, against: 'a weight in the hand', view: [58, 6], frame: ELBOW,
    work: { 'Biceps brachii': 1, Brachialis: 0.95, Brachioradialis: 0.6, 'Pronator teres': 0.3, 'Flexor carpi radialis': 0.25, 'Flexor carpi ulnaris': 0.25, 'Front deltoid': 0.2, ...GRIP },
    yield: ['Triceps, long head', 'Triceps, short heads', 'Anconeus'],
  },
  {
    id: 'straighten-elbow', name: 'Straighten the elbow', also: 'elbow extension triceps pushdown', region: 'Elbow and forearm', sides: 'one', say: 'Push the hand down until the arm is straight.',
    from: { 'elbow.flex': 132, 'forearm.pronate': 90, 'shoulder.forward': 8, ...fist(0.9) }, to: { 'elbow.flex': 2, 'forearm.pronate': 90, ...fist(0.9) }, load: 'steady', against: 'a cable', view: [140, 6], frame: ELBOW,
    work: { 'Triceps, short heads': 1, 'Triceps, long head': 0.8, Anconeus: 0.6, ...GRIP },
    yield: ['Biceps brachii', 'Brachialis', 'Brachioradialis'],
  },
  {
    id: 'palm-up', name: 'Turn the palm up', also: 'supination', region: 'Elbow and forearm', sides: 'one', say: 'Rotate the forearm so the palm faces the ceiling, like tightening a screw with the right hand.',
    from: { 'elbow.flex': 90, 'forearm.pronate': 156, ...fist(0.7) }, to: { 'elbow.flex': 90, 'forearm.pronate': 2, ...fist(0.7) }, load: 'steady', against: 'a stiff screw', view: [52, 22], frame: ELBOW,
    work: { 'Biceps brachii': 1, Supinator: 0.9, Brachialis: 0.25, 'Extensor pollicis longus': 0.12, ...GRIP },
    yield: ['Pronator teres', 'Pronator quadratus'],
  },
  {
    id: 'palm-down', name: 'Turn the palm down', also: 'pronation', region: 'Elbow and forearm', sides: 'one', say: 'Rotate the forearm so the palm faces the floor. The radius swings across the ulna.',
    from: { 'elbow.flex': 90, 'forearm.pronate': 2, ...fist(0.7) }, to: { 'elbow.flex': 90, 'forearm.pronate': 156, ...fist(0.7) }, load: 'steady', against: 'a stiff screw', view: [36, 24], frame: ELBOW,
    work: { 'Pronator quadratus': 1, 'Pronator teres': 0.9, 'Flexor carpi radialis': 0.3, Brachioradialis: 0.2, ...GRIP },
    yield: ['Supinator', 'Biceps brachii'],
  },
  // ---- Wrist and hand ----
  {
    id: 'wrist-bend', name: 'Bend the wrist', also: 'wrist flexion wrist curl', region: 'Wrist and hand', sides: 'one', say: 'Bring the palm toward the forearm.',
    from: { 'elbow.flex': 70, 'wrist.flex': -20, ...fist(0.5) }, to: { 'elbow.flex': 70, 'wrist.flex': 68, ...fist(0.5) }, load: 'steady', against: 'a weight in the hand', view: [40, 24], frame: FOREARM,
    work: { 'Flexor carpi radialis': 1, 'Flexor carpi ulnaris': 1, 'Palmaris longus': 0.6, 'Flexor digitorum superficialis': 0.6, 'Flexor digitorum profundus': 0.4 },
    yield: ['Extensor carpi radialis longus', 'Extensor carpi radialis brevis', 'Extensor carpi ulnaris', 'Extensor digitorum'],
  },
  {
    id: 'wrist-back', name: 'Bend the wrist back', also: 'wrist extension', region: 'Wrist and hand', sides: 'one', say: 'Lift the back of the hand, as when you rev a motorcycle.',
    from: { 'elbow.flex': 70, 'forearm.pronate': 140, 'wrist.flex': 25, ...fist(0.6) }, to: { 'elbow.flex': 70, 'forearm.pronate': 140, 'wrist.flex': -62, ...fist(0.6) }, load: 'steady', against: 'a weight in the hand', view: [64, 26], frame: FOREARM,
    work: { 'Extensor carpi radialis brevis': 1, 'Extensor carpi radialis longus': 0.9, 'Extensor carpi ulnaris': 0.9, 'Extensor digitorum': 0.5, 'Extensor indicis': 0.25, 'Extensor digiti minimi': 0.25 },
    yield: ['Flexor carpi radialis', 'Flexor carpi ulnaris', 'Palmaris longus'],
  },
  {
    id: 'wrist-thumbward', name: 'Tilt the hand toward the thumb', also: 'radial deviation', region: 'Wrist and hand', sides: 'one', say: 'Tip the hand to the thumb side.',
    from: { 'elbow.flex': 70, 'wrist.radial': -12 }, to: { 'elbow.flex': 70, 'wrist.radial': 20 }, load: 'range', against: 'the stretch of the other side', view: [24, 30], frame: FOREARM,
    work: { 'Extensor carpi radialis longus': 1, 'Flexor carpi radialis': 0.85, 'Abductor pollicis longus': 0.6, 'Extensor carpi radialis brevis': 0.5, 'Extensor pollicis brevis': 0.5 },
    yield: ['Flexor carpi ulnaris', 'Extensor carpi ulnaris'],
  },
  {
    id: 'wrist-outward', name: 'Tilt the hand toward the little finger', also: 'ulnar deviation', region: 'Wrist and hand', sides: 'one', say: 'Tip the hand to the little-finger side, as when you swing a hammer.',
    from: { 'elbow.flex': 70, 'wrist.radial': 12 }, to: { 'elbow.flex': 70, 'wrist.radial': -30 }, load: 'range', against: 'the stretch of the other side', view: [24, 30], frame: FOREARM,
    work: { 'Flexor carpi ulnaris': 1, 'Extensor carpi ulnaris': 1 },
    yield: ['Flexor carpi radialis', 'Extensor carpi radialis longus', 'Abductor pollicis longus'],
  },
  {
    id: 'fist', name: 'Make a fist', also: 'grip grasp finger flexion', region: 'Wrist and hand', sides: 'one', say: 'Close the hand hard. The muscles on the back of the forearm brace the wrist, so they work too.',
    from: { 'elbow.flex': 78, 'forearm.pronate': 60 }, to: { 'elbow.flex': 78, 'forearm.pronate': 60, 'wrist.flex': -18, ...fist(1) }, load: 'range', against: 'a handle', view: [30, 26], frame: FOREARM,
    work: { 'Flexor digitorum profundus': 1, 'Flexor digitorum superficialis': 0.9, 'Flexor pollicis longus': 0.8, 'Flexor pollicis brevis': 0.6, 'Adductor pollicis': 0.6, 'Extensor carpi radialis brevis': 0.55, 'Dorsal interossei of the hand': 0.5, 'Palmar interossei': 0.5, 'Extensor carpi radialis longus': 0.4, 'Extensor carpi ulnaris': 0.4, 'Opponens pollicis': 0.4 },
    yield: ['Extensor digitorum', 'Extensor pollicis longus', 'Extensor indicis'],
  },
  {
    id: 'open-hand', name: 'Open the hand', also: 'finger extension', region: 'Wrist and hand', sides: 'one', say: 'Straighten and spread the fingers.',
    from: { 'elbow.flex': 78, 'forearm.pronate': 130, ...fist(0.75) }, to: { 'elbow.flex': 78, 'forearm.pronate': 130, 'finger2.mcp': -18, 'finger3.mcp': -18, 'finger4.mcp': -18, 'finger5.mcp': -18, 'finger2.ip': -4, 'finger3.ip': -4, 'finger4.ip': -4, 'finger5.ip': -4, 'finger2.spread': 12, 'finger4.spread': 10, 'finger5.spread': 14, 'thumb.flex': -18, 'thumb.ip': -10 }, load: 'range', against: 'an elastic band', view: [58, 30], frame: FOREARM,
    work: { 'Extensor digitorum': 1, 'Extensor pollicis longus': 0.8, 'Extensor indicis': 0.8, 'Extensor digiti minimi': 0.8, 'Extensor pollicis brevis': 0.6, 'Abductor pollicis longus': 0.6 },
    yield: ['Flexor digitorum profundus', 'Flexor digitorum superficialis', 'Flexor pollicis longus'],
  },
  {
    id: 'knuckles', name: 'Bend at the knuckles', also: 'lumbrical grip tabletop hand intrinsic plus', region: 'Wrist and hand', sides: 'one', say: 'Bend the knuckles and keep the fingers straight, the way you hold a plate. The long flexors would curl the fingers, so the small muscles inside the hand do this.',
    from: { 'elbow.flex': 78, 'forearm.pronate': 80, 'finger2.mcp': -8, 'finger3.mcp': -8, 'finger4.mcp': -8, 'finger5.mcp': -8 }, to: { 'elbow.flex': 78, 'forearm.pronate': 80, 'finger2.mcp': 74, 'finger3.mcp': 76, 'finger4.mcp': 78, 'finger5.mcp': 80, 'finger2.ip': -2, 'finger3.ip': -2, 'finger4.ip': -2, 'finger5.ip': -2, 'thumb.palmar': 24 }, load: 'range', against: 'a plate held flat', view: [-10, 52], frame: HAND.slice(1),
    work: { 'Lumbricals of the hand': 1, 'Dorsal interossei of the hand': 0.9, 'Palmar interossei': 0.9, 'Flexor digiti minimi of the hand': 0.7 },
    yield: ['Extensor digitorum', 'Extensor indicis', 'Extensor digiti minimi'],
  },
  {
    id: 'spread', name: 'Spread the fingers', also: 'finger abduction', region: 'Wrist and hand', sides: 'one', say: 'Fan the fingers apart.',
    from: { 'elbow.flex': 60, 'forearm.pronate': 150, 'finger2.spread': -6, 'finger4.spread': -6, 'finger5.spread': -8 }, to: { 'elbow.flex': 60, 'forearm.pronate': 150, 'finger2.spread': 15, 'finger4.spread': 13, 'finger5.spread': 15, 'thumb.flex': -20 }, load: 'range', against: 'an elastic band', view: [40, 42], frame: HAND,
    work: { 'Dorsal interossei of the hand': 1, 'Abductor digiti minimi of the hand': 1, 'Abductor pollicis longus': 0.5, 'Extensor pollicis brevis': 0.5, 'Extensor digitorum': 0.3 },
    yield: ['Palmar interossei', 'Adductor pollicis'],
  },
  {
    id: 'pinch', name: 'Touch thumb to little finger', also: 'thumb opposition', region: 'Wrist and hand', sides: 'one', say: 'Roll the thumb across the palm to meet the little finger.',
    from: { 'elbow.flex': 78 }, to: { 'elbow.flex': 78, 'thumb.palmar': 42, 'thumb.roll': 46, 'thumb.flex': 34, 'thumb.mcp': 32, 'thumb.ip': 24, 'finger5.mcp': 58, 'finger5.ip': 48, 'finger4.mcp': 24, 'finger4.ip': 20 }, load: 'range', against: 'a coin held between them', view: [-52, 44], frame: ['Scaphoid bone', 'Hamate bone', ...HAND.slice(1)],
    work: { 'Opponens pollicis': 1, 'Opponens digiti minimi of the hand': 0.9, 'Abductor pollicis brevis': 0.8, 'Flexor pollicis brevis': 0.8, 'Flexor digiti minimi of the hand': 0.7, 'Flexor pollicis longus': 0.5 },
    yield: ['Extensor pollicis longus', 'Abductor pollicis longus', 'Extensor digiti minimi'],
  },
  {
    id: 'key-grip', name: 'Press the thumb to the hand', also: 'thumb adduction key pinch lateral pinch grip paper froment', region: 'Wrist and hand', sides: 'one', say: 'Hold a key, or a sheet of paper, between the thumb and the index finger. If the ulnar nerve fails, the tip of the thumb has to bend to keep hold of it.',
    from: { 'elbow.flex': 78, 'thumb.palmar': 30, 'thumb.flex': -12, 'finger2.mcp': 20, 'finger2.ip': 24 }, to: { 'elbow.flex': 78, 'thumb.palmar': 2, 'thumb.flex': 12, 'thumb.mcp': 20, 'thumb.ip': 12, 'finger2.mcp': 28, 'finger2.ip': 36 }, load: 'range', against: 'a key held tight', view: [-44, 48], frame: HAND.slice(1),
    work: { 'Adductor pollicis': 1, 'Dorsal interossei of the hand': 0.5, 'Flexor pollicis brevis': 0.4, 'Flexor pollicis longus': 0.4 },
    yield: ['Abductor pollicis brevis', 'Abductor pollicis longus'],
  },
  // ---- Trunk and breathing ----
  {
    id: 'curl-up', name: 'Curl the trunk forward', also: 'sit-up crunch trunk flexion', region: 'Trunk and breathing', sides: 'whole', say: 'Bring the ribs toward the pelvis, as in a sit-up.',
    from: { 'trunk.flex': -4 }, to: { 'trunk.flex': 62, 'neck.flex': 24, ...hang(50) }, load: 'steady', against: 'the weight of the upper body', view: [64, 2], frame: TRUNK,
    work: { 'Rectus abdominis': 1, 'External oblique': 0.7, 'Internal oblique': 0.65, 'Transversus abdominis': 0.4, Pyramidalis: 0.3, 'Psoas major': 0.25, Sternocleidomastoid: 0.3 },
    yield: ['Longissimus', 'Iliocostalis', 'Spinalis', 'Multifidus', 'Quadratus lumborum'],
  },
  {
    id: 'straighten-back', name: 'Straighten the back', also: 'back extension trunk extension', region: 'Trunk and breathing', sides: 'whole', say: 'From bent forward, raise the trunk until it arches.',
    from: { 'trunk.flex': 66, 'neck.flex': 14, ...hang(62) }, to: { 'trunk.flex': -20, 'neck.flex': -14 }, load: { sine: 'trunk.flex', plus: 24 }, against: 'the weight of the upper body', view: [136, 4], frame: TRUNK,
    work: { Longissimus: 1, Iliocostalis: 0.95, Spinalis: 0.8, Multifidus: 0.8, Semispinalis: 0.6, 'Quadratus lumborum': 0.4, Rotatores: 0.3, Interspinales: 0.3 },
    yield: ['Rectus abdominis', 'External oblique', 'Internal oblique'],
  },
  {
    id: 'side-bend', name: 'Bend to the side', also: 'lateral flexion of the trunk', region: 'Trunk and breathing', sides: 'one', say: 'Slide one hand down the thigh.',
    from: { 'trunk.side': -4 }, to: { 'trunk.side': 33, 'neck.side': 12, 'shoulder.out': 12, 'shoulder.out.o': -26 }, load: 'range', against: 'a cable or band', view: [170, 2], frame: TRUNK,
    work: { 'Internal oblique': 1, 'External oblique': 0.9, 'Quadratus lumborum': 0.9, Iliocostalis: 0.7, Longissimus: 0.5, 'Latissimus dorsi': 0.35, 'Rectus abdominis': 0.3, 'Psoas major': 0.3, Intertransversarii: 0.3 },
    yield: [],
  },
  {
    id: 'twist', name: 'Twist the trunk', also: 'trunk rotation', region: 'Trunk and breathing', sides: 'one', say: 'Turn the chest over still hips. The internal oblique of one side pulls with the external oblique of the other.',
    to: { 'trunk.turn': 38, 'neck.turn': 16 }, load: 'range', against: 'a cable or band', view: [18, 6], frame: TRUNK,
    work: { 'Internal oblique': 1, Iliocostalis: 0.4, Longissimus: 0.4, 'Splenius cervicis': 0.2 },
    across: { 'External oblique': 1, Multifidus: 0.5, Semispinalis: 0.5, Rotatores: 0.5 },
    yield: [],
  },
  {
    id: 'breathe-in', name: 'Breathe in', also: 'inhale inspiration', region: 'Trunk and breathing', sides: 'whole', say: 'The diaphragm flattens and the ribs swing up and out, so air flows in.',
    to: { breathe: 1 }, seconds: 5, load: 'range', against: 'the spring of the lungs and ribs', view: [30, 6], frame: CHEST,
    work: { Diaphragm: 1, 'External intercostals': 0.8, 'Scalenus anterior': 0.4, 'Scalenus medius': 0.4, 'Levatores costarum': 0.35, 'Scalenus posterior': 0.3, 'Serratus posterior superior': 0.2 },
    yield: ['Internal intercostals', 'Transversus thoracis'],
  },
  {
    id: 'breathe-out', name: 'Breathe out hard', also: 'exhale expiration cough', region: 'Trunk and breathing', sides: 'whole', say: 'Quiet breathing out needs no muscle. To blow out a candle, the belly and ribs squeeze.',
    from: { breathe: 1 }, to: { breathe: -0.35, 'trunk.flex': 6 }, seconds: 4, load: 'range', against: 'the air you push out', view: [30, 6], frame: CHEST,
    work: { 'Transversus abdominis': 1, 'Internal intercostals': 1, 'External oblique': 0.8, 'Internal oblique': 0.8, 'Innermost intercostals': 0.8, 'Rectus abdominis': 0.7, 'Transversus thoracis': 0.7, 'Serratus posterior inferior': 0.4, 'Quadratus lumborum': 0.2 },
    yield: ['Diaphragm', 'External intercostals'],
  },
  // ---- Hip ----
  {
    id: 'knee-lift', name: 'Lift the knee', also: 'hip flexion march', region: 'Hip', sides: 'one', say: 'Raise the thigh in front of you, as when you climb a stair.',
    to: { 'hip.flex': 98, 'knee.flex': 100, 'ankle.dorsiflex': 4 }, load: { sine: 'hip.flex' }, against: 'the weight of the leg', view: [42, 4], frame: HIPS,
    work: { 'Psoas major': 1, Iliacus: 1, 'Rectus femoris': 0.7, Sartorius: 0.6, 'Tensor fasciae latae': 0.6, Pectineus: 0.5, 'Adductor longus': 0.4, 'Adductor brevis': 0.3, 'External oblique': 0.25 },
    across: { 'Gluteus medius': 0.55, 'Gluteus minimus': 0.45, Soleus: 0.25 },
    yield: ['Gluteus maximus', 'Adductor magnus'],
  },
  {
    id: 'kick-back', name: 'Swing the leg back', also: 'hip extension', region: 'Hip', sides: 'one', say: 'Drive the thigh behind you.',
    from: { 'hip.flex': 12 }, to: { 'hip.flex': -24, 'pelvis.tilt': 6 }, load: 'range', against: 'a cable or band', view: [142, 2], frame: HIPS,
    work: { 'Gluteus maximus': 1, 'Biceps femoris, long head': 0.7, Semitendinosus: 0.7, Semimembranosus: 0.7, Longissimus: 0.35, Multifidus: 0.35 },
    across: { 'Gluteus medius': 0.5, 'Gluteus minimus': 0.4 },
    yield: ['Psoas major', 'Iliacus', 'Rectus femoris', 'Tensor fasciae latae'],
  },
  {
    id: 'leg-out', name: 'Swing the leg out', also: 'hip abduction', region: 'Hip', sides: 'one', say: 'Lift the leg to the side.',
    to: { 'hip.out': 42 }, load: { sine: 'hip.out', plus: 20 }, against: 'the weight of the leg', view: [150, 4], frame: HIPS,
    work: { 'Gluteus medius': 1, 'Gluteus minimus': 0.9, 'Tensor fasciae latae': 0.7, 'Gluteus maximus': 0.35, Sartorius: 0.3, Piriformis: 0.3, 'Quadratus lumborum': 0.3 },
    across: { 'Gluteus medius': 0.5, 'Gluteus minimus': 0.4 },
    yield: ['Adductor longus', 'Adductor brevis', 'Adductor magnus', 'Gracilis', 'Pectineus'],
  },
  {
    id: 'leg-in', name: 'Squeeze the leg inward', also: 'hip adduction', region: 'Hip', sides: 'one', say: 'Pull the leg toward and across the midline.',
    from: { 'hip.out': 34 }, to: { 'hip.out': -14, 'hip.flex': 14 }, load: 'steady', against: 'a cable or band', view: [16, 2], frame: HIPS,
    work: { 'Adductor longus': 1, 'Adductor brevis': 0.9, 'Adductor magnus': 0.8, Pectineus: 0.7, Gracilis: 0.7, 'Obturator externus': 0.3 },
    yield: ['Gluteus medius', 'Gluteus minimus', 'Tensor fasciae latae'],
  },
  {
    id: 'thigh-out', name: 'Turn the thigh outward', also: 'hip external rotation', region: 'Hip', sides: 'one', say: 'Roll the leg so the toes point away. The small deep rotators do most of this.',
    from: { 'hip.twist': 20 }, to: { 'hip.twist': -43 }, load: 'range', against: 'the stretch of the joint', view: [164, 0], frame: ['Hip bone', 'Femur', 'Sacrum'],
    work: { 'Obturator internus': 1, 'Quadratus femoris': 0.9, Piriformis: 0.8, 'Superior gemellus': 0.8, 'Inferior gemellus': 0.8, 'Obturator externus': 0.8, 'Gluteus maximus': 0.7, Sartorius: 0.3 },
    yield: ['Gluteus minimus', 'Tensor fasciae latae'],
  },
  {
    id: 'thigh-in', name: 'Turn the thigh inward', also: 'hip internal rotation', region: 'Hip', sides: 'one', say: 'Roll the leg so the toes point in.',
    from: { 'hip.twist': -20 }, to: { 'hip.twist': 38 }, load: 'range', against: 'the stretch of the joint', view: [48, 2], frame: ['Hip bone', 'Femur', 'Sacrum'],
    work: { 'Gluteus minimus': 1, 'Tensor fasciae latae': 0.9, 'Gluteus medius': 0.8, 'Adductor longus': 0.3, Pectineus: 0.3 },
    yield: ['Obturator internus', 'Quadratus femoris', 'Piriformis', 'Superior gemellus', 'Inferior gemellus'],
  },
  // ---- Knee ----
  {
    id: 'knee-straight', name: 'Straighten the knee', also: 'knee extension leg extension kick', region: 'Knee', sides: 'one', say: 'Sitting, lift the foot until the leg is level. It is hardest at the top.',
    from: { 'hip.flex': 84, 'knee.flex': 92, 'hip.flex.o': 84, 'knee.flex.o': 88 }, to: { 'hip.flex': 84, 'knee.flex': 0, 'ankle.dorsiflex': 6, 'hip.flex.o': 84, 'knee.flex.o': 88 }, load: { sine: 'shin' }, against: 'a weight at the ankle', view: [52, 8], frame: LEG,
    work: { 'Vastus lateralis': 1, 'Vastus medialis': 1, 'Vastus intermedius': 0.95, 'Rectus femoris': 0.9, 'Psoas major': 0.2, Iliacus: 0.2 },
    yield: ['Biceps femoris', 'Semitendinosus', 'Semimembranosus', 'Gastrocnemius'],
  },
  {
    id: 'knee-bend', name: 'Bend the knee', also: 'knee flexion hamstring curl', region: 'Knee', sides: 'one', say: 'Bring the heel toward the buttock.',
    to: { 'knee.flex': 126, 'ankle.dorsiflex': 4 }, load: { sine: 'knee.flex' }, against: 'a weight at the ankle', view: [140, 2], frame: LEG,
    work: { 'Biceps femoris': 1, Semitendinosus: 1, Semimembranosus: 0.95, Gastrocnemius: 0.5, Gracilis: 0.4, Sartorius: 0.4, Popliteus: 0.4, Plantaris: 0.2 },
    across: { 'Gluteus medius': 0.45 },
    yield: ['Vastus lateralis', 'Vastus medialis', 'Vastus intermedius', 'Rectus femoris'],
  },
  // ---- Ankle and foot ----
  {
    id: 'heel-raise', name: 'Rise onto the toes', also: 'calf raise plantar flexion', region: 'Ankle and foot', sides: 'both', say: 'Lift the heels and stand on the balls of the feet.',
    from: toes(0), to: toes(36), feet: 2, load: 'steady', against: 'body weight', view: [146, 2], frame: CALF,
    work: { Gastrocnemius: 1, Soleus: 0.95, 'Tibialis posterior': 0.5, 'Fibularis longus': 0.5, 'Fibularis brevis': 0.5, 'Flexor hallucis longus': 0.45, 'Flexor digitorum longus': 0.4, 'Abductor hallucis': 0.35, 'Flexor hallucis brevis': 0.35, Plantaris: 0.3 },
    yield: ['Tibialis anterior', 'Extensor digitorum longus', 'Extensor hallucis longus'],
  },
  {
    id: 'foot-up', name: 'Pull the foot up', also: 'dorsiflexion', region: 'Ankle and foot', sides: 'one', say: 'Lift the toes and forefoot toward the shin.',
    from: { 'ankle.dorsiflex': -28 }, to: { 'ankle.dorsiflex': 24, 'toes.flex': -18, 'toe1.flex': -22 }, load: 'range', against: 'a band around the foot', view: [34, 8], frame: CALF,
    work: { 'Tibialis anterior': 1, 'Extensor digitorum longus': 0.7, 'Extensor hallucis longus': 0.7, 'Fibularis tertius': 0.5 },
    yield: ['Gastrocnemius', 'Soleus', 'Tibialis posterior'],
  },
  {
    id: 'sole-in', name: 'Turn the sole inward', also: 'inversion', region: 'Ankle and foot', sides: 'one', say: 'Roll the foot so the sole faces the other foot.',
    from: { 'foot.invert': -6 }, to: { 'foot.invert': 31 }, load: 'range', against: 'a band around the foot', view: [150, 6], frame: CALF,
    work: { 'Tibialis posterior': 1, 'Tibialis anterior': 0.75, 'Flexor digitorum longus': 0.4, 'Flexor hallucis longus': 0.3 },
    yield: ['Fibularis longus', 'Fibularis brevis'],
  },
  {
    id: 'sole-out', name: 'Turn the sole outward', also: 'eversion', region: 'Ankle and foot', sides: 'one', say: 'Roll the foot so the sole faces away.',
    from: { 'foot.invert': 10 }, to: { 'foot.invert': -18 }, load: 'range', against: 'a band around the foot', view: [96, 8], frame: CALF,
    work: { 'Fibularis longus': 1, 'Fibularis brevis': 1, 'Fibularis tertius': 0.5, 'Extensor digitorum longus': 0.3 },
    yield: ['Tibialis posterior', 'Tibialis anterior'],
  },
  {
    id: 'toe-curl', name: 'Curl the toes', also: 'toe flexion', region: 'Ankle and foot', sides: 'one', say: 'Grip the ground with the toes.',
    from: { 'toes.flex': -10, 'toe1.flex': -10 }, to: { 'toes.flex': 34, 'toe1.flex': 30, 'toes.curl': 48, 'toe1.curl': 36 }, load: 'range', against: 'a towel under the foot', view: [104, -14], frame: FOOT,
    work: { 'Flexor digitorum longus': 1, 'Flexor hallucis longus': 1, 'Flexor digitorum brevis': 0.8, 'Flexor hallucis brevis': 0.7, 'Quadratus plantae': 0.6, 'Lumbricals of the foot': 0.5, 'Flexor digiti minimi of the foot': 0.5, 'Abductor hallucis': 0.4, 'Abductor digiti minimi of the foot': 0.4, 'Plantar interossei': 0.4 },
    yield: ['Extensor digitorum longus', 'Extensor hallucis longus', 'Extensor digitorum brevis'],
  },
  {
    id: 'toe-lift', name: 'Lift the toes', also: 'toe extension', region: 'Ankle and foot', sides: 'one', say: 'Raise the toes and keep the ball of the foot down.',
    to: { 'toes.flex': -48, 'toe1.flex': -58 }, load: 'range', against: 'the stretch of the sole', view: [30, 22], frame: FOOT,
    work: { 'Extensor digitorum longus': 1, 'Extensor hallucis longus': 1, 'Extensor digitorum brevis': 0.8, 'Extensor hallucis brevis': 0.8, 'Tibialis anterior': 0.2 },
    yield: ['Flexor digitorum longus', 'Flexor hallucis longus', 'Flexor digitorum brevis'],
  },
  // ---- Jaw and throat ----
  {
    id: 'open-mouth', name: 'Open the mouth', also: 'jaw opening yawn', region: 'Jaw and throat', sides: 'both', say: 'The jaw swings down and slides forward at the same time.',
    to: { 'jaw.open': 27, 'jaw.glide': 1 }, load: 'range', against: 'the closing muscles', view: [58, 2], frame: FACE,
    work: { 'Lateral pterygoid': 1, Digastric: 0.9, Geniohyoid: 0.6, Mylohyoid: 0.6, Platysma: 0.3 },
    yield: ['Masseter', 'Temporalis', 'Medial pterygoid'],
  },
  {
    id: 'bite', name: 'Bite', also: 'chew clench jaw closing', region: 'Jaw and throat', sides: 'both', say: 'Close the jaw hard on something firm.',
    from: { 'jaw.open': 20, 'jaw.glide': 0.7 }, to: { 'jaw.open': 1 }, load: 'range', against: 'food between the teeth', view: [58, 2], frame: FACE,
    work: { Masseter: 1, Temporalis: 1, 'Medial pterygoid': 0.9 },
    yield: ['Digastric', 'Lateral pterygoid'],
  },
  {
    id: 'swallow', name: 'Swallow', also: 'swallowing', region: 'Jaw and throat', sides: 'both', say: 'The tongue lifts, the larynx rises to shut the airway, and the throat squeezes from top to bottom.',
    to: { swallow: 1 }, seconds: 3.4, load: 'range', against: 'a mouthful of food', view: [64, -2], frame: ['Mandible', 'Hyoid bone', 'Manubrium of sternum'],
    work: { Mylohyoid: 1, Geniohyoid: 0.9, Digastric: 0.8, Stylohyoid: 0.8, Thyrohyoid: 0.8, Palatopharyngeus: 0.7, Stylopharyngeus: 0.7, 'Superior pharyngeal constrictor': 1, 'Middle pharyngeal constrictor': 1, 'Inferior pharyngeal constrictor': 1, Hyoglossus: 0.5, Sternohyoid: 0.5, Sternothyroid: 0.5, Omohyoid: 0.4 },
    timing: { Mylohyoid: [[0.24, 0.12, 1]], Hyoglossus: [[0.26, 0.12, 0.5]], Geniohyoid: [[0.32, 0.14, 0.9]], Digastric: [[0.3, 0.14, 0.8]], Stylohyoid: [[0.3, 0.14, 0.8]], Thyrohyoid: [[0.4, 0.14, 0.8]], Palatopharyngeus: [[0.36, 0.12, 0.7]], Stylopharyngeus: [[0.36, 0.12, 0.7]], 'Superior pharyngeal constrictor': [[0.4, 0.09, 1]], 'Middle pharyngeal constrictor': [[0.5, 0.09, 1]], 'Inferior pharyngeal constrictor': [[0.6, 0.1, 1]], Sternohyoid: [[0.74, 0.12, 0.5]], Sternothyroid: [[0.74, 0.12, 0.5]], Omohyoid: [[0.74, 0.12, 0.4]] },
    yield: ['Cricothyroid'],
  },
  {
    id: 'voice-low', name: 'Lower the voice box', also: 'larynx depression hyoid yawn low note deep voice', region: 'Jaw and throat', sides: 'both', say: 'After a swallow the strap muscles of the neck draw the hyoid bone and the larynx down again. They also hold them low for a yawn or a deep note.',
    from: { swallow: 1 }, to: { swallow: -0.3 }, seconds: 3, load: 'range', against: 'the muscles above the hyoid bone', view: [40, -2], frame: ['Mandible', 'Hyoid bone', 'Manubrium of sternum', 'Clavicle'],
    work: { Sternothyroid: 1, Sternohyoid: 1, Omohyoid: 0.8 },
    yield: ['Mylohyoid', 'Geniohyoid', 'Stylohyoid', 'Thyrohyoid', 'Stylopharyngeus'],
  },
  // ---- Whole body ----
  {
    id: 'walk', name: 'Walk', also: 'gait walking stride', region: 'Whole body', sides: 'whole', say: 'Each muscle works in a short burst. Follow the calf as it pushes off and the shin as it lifts the toes.',
    cycle: walk, seconds: 1.6, feet: 3, load: 'steady', against: 'body weight', view: [58, 4], frame: ALL,
    work: {
      Soleus: 0.75, Gastrocnemius: 0.7, 'Gluteus medius': 0.4, 'Gluteus minimus': 0.35, 'Tibialis anterior': 0.45, 'Vastus lateralis': 0.35, 'Vastus medialis': 0.35, 'Gluteus maximus': 0.35,
      'Biceps femoris, long head': 0.4, Semitendinosus: 0.4, Semimembranosus: 0.4, 'Psoas major': 0.45, Iliacus: 0.45, 'Rectus femoris': 0.25, 'Tibialis posterior': 0.4, 'Fibularis longus': 0.35, 'Adductor magnus': 0.35, 'Adductor longus': 0.3,
      'Tensor fasciae latae': 0.25, 'Flexor hallucis longus': 0.3, 'Extensor digitorum longus': 0.35, Sartorius: 0.2, Gracilis: 0.2, Longissimus: 0.2, 'Rear deltoid': 0.12,
    },
    timing: {
      Soleus: [[0.4, 0.2, 0.75], [0.18, 0.14, 0.3]], Gastrocnemius: [[0.4, 0.17, 0.7], [0.2, 0.12, 0.25]], 'Gluteus medius': [[0.06, 0.12, 0.4], [0.27, 0.14, 0.2]], 'Gluteus minimus': [[0.08, 0.13, 0.35], [0.28, 0.14, 0.2]],
      'Tibialis anterior': [[0.02, 0.08, 0.45], [0.66, 0.1, 0.28], [0.92, 0.1, 0.25]], 'Vastus lateralis': [[0.05, 0.12, 0.35]], 'Vastus medialis': [[0.05, 0.12, 0.35]], 'Gluteus maximus': [[0.04, 0.13, 0.35]],
      'Biceps femoris, long head': [[0.94, 0.12, 0.4]], Semitendinosus: [[0.92, 0.12, 0.4]], Semimembranosus: [[0.93, 0.12, 0.4]], 'Psoas major': [[0.61, 0.13, 0.45]], Iliacus: [[0.61, 0.13, 0.45]],
      'Rectus femoris': [[0.59, 0.07, 0.25], [0.02, 0.07, 0.15]], 'Tibialis posterior': [[0.08, 0.1, 0.25], [0.38, 0.15, 0.4]], 'Fibularis longus': [[0.4, 0.16, 0.35]], 'Adductor magnus': [[0.96, 0.12, 0.35]], 'Adductor longus': [[0.6, 0.12, 0.3]],
      'Tensor fasciae latae': [[0.24, 0.18, 0.25]], 'Flexor hallucis longus': [[0.42, 0.15, 0.3]], 'Extensor digitorum longus': [[0.02, 0.09, 0.35], [0.72, 0.16, 0.25]], Sartorius: [[0.64, 0.1, 0.2]], Gracilis: [[0.74, 0.14, 0.2]],
      Longissimus: [[0.03, 0.08, 0.2], [0.53, 0.08, 0.2]], 'Rear deltoid': [[0.82, 0.14, 0.12]],
    },
    yield: [],
  },
  {
    id: 'squat', name: 'Squat', also: 'knee bend sit to stand', region: 'Whole body', sides: 'whole', say: 'Sit down between the heels and stand up again. The deeper you go, the harder the thighs and hips pull.',
    from: stance({ knee: 0, ankle: 0, lean: 0, out: 12 }), to: { ...stance({ knee: 112, ankle: 25, lean: 40, out: 12 }), ...reach(76) }, feet: 1, load: { sine: 'thigh' }, against: 'body weight and a bar', view: [52, 4], frame: ALL,
    work: { 'Vastus lateralis': 1, 'Vastus medialis': 1, 'Vastus intermedius': 0.95, 'Gluteus maximus': 0.85, 'Adductor magnus': 0.75, 'Rectus femoris': 0.55, Longissimus: 0.5, Iliocostalis: 0.45, Multifidus: 0.45, Soleus: 0.4, Semimembranosus: 0.35, Semitendinosus: 0.35, 'Biceps femoris, long head': 0.35, 'Gluteus medius': 0.35, 'Transversus abdominis': 0.3, Gastrocnemius: 0.25 },
    yield: [],
  },
  {
    id: 'hinge', name: 'Hinge and lift', also: 'deadlift hip hinge', region: 'Whole body', sides: 'whole', say: 'Bend at the hips with a flat back to pick something up, then stand tall. This is a deadlift.',
    from: { ...stance({ knee: 0, ankle: 0, lean: 0 }), ...fist(0.9), 'forearm.pronate': 90 }, to: { ...stance({ knee: 34, ankle: 6, lean: 70 }), ...hang(70), ...fist(0.9), 'forearm.pronate': 90 }, feet: 1, load: { sine: 'lean', plus: 8 }, against: 'a bar in the hands', view: [122, 4], frame: ALL,
    work: { 'Gluteus maximus': 1, 'Biceps femoris, long head': 0.9, Semitendinosus: 0.9, Semimembranosus: 0.9, Longissimus: 0.9, Iliocostalis: 0.9, Multifidus: 0.7, 'Adductor magnus': 0.7, Spinalis: 0.6, 'Flexor digitorum profundus': 0.6, 'Flexor digitorum superficialis': 0.5, 'Vastus lateralis': 0.45, 'Vastus medialis': 0.45, 'Latissimus dorsi': 0.4, 'Upper trapezius': 0.4, 'Middle trapezius': 0.4, 'Transversus abdominis': 0.35 },
    yield: [],
  },
]
