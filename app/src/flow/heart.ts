// The heartbeat in numbers and words. `beat` runs from 0 to 1, starting as the atria are told to squeeze.
import type { Sex } from '../body/atlas.ts'

const bump = (x: number, c: number, w: number, h: number) => h * Math.exp(-(((x - c) / w) ** 2))

/** Shape of one heartbeat on an electrocardiogram, roughly -0.3 to 1. QT shortens with a faster beat. */
export function ecg(beat: number, bpm: number): number {
  const sec = 60 / bpm
  const x = beat * sec
  // Milliseconds barely change with rate, except that the T wave comes sooner
  const t = 0.16 + 0.3 * Math.sqrt(Math.min(1.1, sec))
  return bump(x, 0.05, 0.026, 0.13) + bump(x, 0.142, 0.008, -0.12) + bump(x, 0.164, 0.0095, 1) + bump(x, 0.188, 0.01, -0.24) + bump(x, t, 0.05, 0.27)
}

export interface HeartPhase { from: number; name: string; say: string }

/** Phases of a beat, as shares of it, for a given rate */
export function phases(bpm: number): HeartPhase[] {
  const s = bpm / 60
  // Squeezing takes about 0.3 s at rest and shortens far less than filling does
  const systole = 0.36 / Math.sqrt(Math.max(0.6, s))
  const a = 0.16 * s
  return [
    { from: 0, name: 'Atria', say: 'A wave of current starts in the right atrium. Both atria squeeze and top up the ventricles.' },
    { from: a, name: 'Ventricles', say: 'The valves to the atria snap shut and blood is driven into the aorta and to the lungs.' },
    { from: Math.min(0.8, a + systole * s * 0.86), name: 'Filling', say: 'The ventricles relax, the outlet valves close, and blood pours in for the next beat.' },
  ]
}

export function phaseAt(beat: number, bpm: number): HeartPhase {
  const p = phases(bpm)
  return [...p].reverse().find((x) => beat >= x.from) ?? p[0]
}

/** Millilitres per beat: rises with effort, then levels off as filling time runs short. Women's hearts are smaller
 *  and move 0.78 times as much (75 and 96 ml in 800 MRI scans, Petersen et al. 2017). */
export const strokeVolume = (bpm: number, sex: Sex) => Math.round((66 + 38 * Math.min(1, Math.max(0, (bpm - 58) / 62)) - 6 * Math.min(1, Math.max(0, (bpm - 160) / 30))) * (sex === 'female' ? 0.78 : 1))

export const litresPerMinute = (bpm: number, sex: Sex) => (bpm * strokeVolume(bpm, sex)) / 1000

export const breathsFor = (bpm: number) => Math.round(12 + Math.max(0, bpm - 64) * 0.24)

export const RATES = [
  { name: 'Asleep', bpm: 52 },
  { name: 'Resting', bpm: 68 },
  { name: 'Walking', bpm: 100 },
  { name: 'Running', bpm: 160 },
]

/** The pressure wave runs far ahead of the blood itself */
export const PULSE_SPEED = 7
export const BLOOD_SPEED = 0.18
/** Averaged from the small veins to the great ones */
export const VEIN_SPEED = 0.12
