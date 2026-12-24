// The nine ways to look at the body offered in the line-up.
export type System = 'skin' | 'fascia' | 'muscle' | 'bone' | 'joint' | 'vessel' | 'nerve' | 'organ' | 'lymph'

export interface SystemInfo {
  key: System
  name: string
  /** where there is little room */
  short?: string
  /** atlas systems drawn solid */
  solid: string[]
  /** atlas systems drawn as a clear shell for orientation */
  ghost: string[]
}

export const SYSTEMS: SystemInfo[] = [
  { key: 'skin', name: 'Skin', solid: ['skin', 'eye'], ghost: [] },
  { key: 'fascia', name: 'Fascia', solid: ['fascia', 'eye'], ghost: [] },
  { key: 'muscle', name: 'Muscles', solid: ['muscle', 'bone', 'joint', 'eye'], ghost: [] },
  { key: 'bone', name: 'Skeleton', short: 'Bones', solid: ['bone', 'joint'], ghost: [] },
  { key: 'joint', name: 'Joints', solid: ['joint'], ghost: ['bone'] },
  { key: 'vessel', name: 'Vessels', solid: ['artery', 'vein', 'heart'], ghost: ['bone'] },
  { key: 'nerve', name: 'Nerves', solid: ['nerve', 'brain', 'eye'], ghost: ['bone'] },
  { key: 'organ', name: 'Organs', solid: ['organ', 'heart', 'spleen'], ghost: ['bone'] },
  { key: 'lymph', name: 'Lymph', solid: ['lymph', 'spleen'], ghost: ['bone'] },
]

export const systemInfo = (k: System) => SYSTEMS.find((s) => s.key === k)!

/** The systems named in an address such as `skeleton-with-nerves`, or none if any word is not a system */
export function systemsIn(address: string): System[] {
  const found = address.split('-with-').map((w) => SYSTEMS.find((s) => s.name.toLowerCase() === w)?.key)
  return found.every((k) => k !== undefined) ? found : []
}
export const addressOf = (shown: System[]) => shown.map((k) => systemInfo(k).name.toLowerCase()).join('-with-')

/** Kinds of display that live in the pack of another system */
export const PACK: Record<string, string> = { eye: 'brain', clear: 'brain', spleen: 'lymph' }

/** Which view shows a given atlas system */
export const HOME: Record<string, System> = {
  skin: 'skin', fascia: 'fascia', muscle: 'muscle', deep: 'muscle', bone: 'bone', joint: 'joint', artery: 'vessel', vein: 'vessel', heart: 'vessel', nerve: 'nerve', brain: 'nerve', organ: 'organ', lymph: 'lymph',
}
