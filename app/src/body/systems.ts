// The eight ways to look at the body offered in the line-up.
export type System = 'skin' | 'muscle' | 'bone' | 'joint' | 'vessel' | 'nerve' | 'organ' | 'lymph'

export interface SystemInfo {
  key: System
  name: string
  /** atlas systems drawn solid */
  solid: string[]
  /** atlas systems drawn as a clear shell for orientation */
  ghost: string[]
}

export const SYSTEMS: SystemInfo[] = [
  { key: 'skin', name: 'Skin', solid: ['skin', 'eye'], ghost: [] },
  { key: 'muscle', name: 'Muscles', solid: ['muscle', 'bone', 'joint', 'eye'], ghost: [] },
  { key: 'bone', name: 'Skeleton', solid: ['bone', 'joint'], ghost: [] },
  { key: 'joint', name: 'Joints', solid: ['joint'], ghost: ['bone'] },
  { key: 'vessel', name: 'Vessels', solid: ['artery', 'vein', 'heart'], ghost: ['bone'] },
  { key: 'nerve', name: 'Nerves', solid: ['nerve', 'brain', 'eye'], ghost: ['bone'] },
  { key: 'organ', name: 'Organs', solid: ['organ', 'heart'], ghost: ['bone'] },
  { key: 'lymph', name: 'Lymph', solid: ['lymph'], ghost: ['bone'] },
]

export const systemInfo = (k: System) => SYSTEMS.find((s) => s.key === k)!

/** Which view shows a given atlas system */
export const HOME: Record<string, System> = {
  skin: 'skin', muscle: 'muscle', fascia: 'muscle', bone: 'bone', joint: 'joint', artery: 'vessel', vein: 'vessel', heart: 'vessel', nerve: 'nerve', brain: 'nerve', organ: 'organ', lymph: 'lymph',
}
