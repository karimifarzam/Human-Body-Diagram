// What a group of lymph nodes takes in: which areas of the body send their lymph through it, and how much of it.
import type { Atlas, Sex, Side } from '../body/atlas.ts'
import type { Ways } from '../flow/ways.ts'

/** Areas in plain words, by the vessels that gather their lymph, the most of it that they take, and the body that
 *  this is so in, if not in both. Trunks, ducts and plexuses only pass it on. */
const AREAS: [vessels: string, area: string, most?: number, only?: Sex][] = [
  ['Superficial lymphatic vessels of upper limb', 'Skin of the arm and hand'],
  ['Deep lymphatic vessels of upper limb', 'Muscles and bones of the arm'],
  ['Superficial lymphatic vessels of upper trunk', 'Skin of the chest and upper back'],
  // The rest runs along the breastbone
  ['Superficial lymphatic vessels of upper trunk', 'Breast', 0.8, 'male'],
  ['Lymphatic vessels of breast', 'Breast', 0.8],
  ['Parasternal lymphatic vessels', 'Inner side of the breast'],
  ['Superficial lymphatic vessels of lower limb', 'Skin of the leg and foot'],
  ['Posterior superficial lymphatic vessels of leg', 'Skin of the back of the calf'],
  ['Deep lymphatic vessels of lower limb', 'Muscles and bones of the leg'],
  ['Superficial lymphatic vessels of lower trunk', 'Skin of the belly, buttock and genitals'],
  ['Lymphatic vessels of uterus', 'Womb'],
  ['Lymphatic vessels of vagina', 'Vagina'],
  ['Lymphatic vessels of ovary', 'Ovary'],
  ['Lymphatic vessels of pelvis', 'Organs of the pelvis', 1, 'male'],
  ['Lymphatic vessels of pelvis', 'Bladder and rectum', 1, 'female'],
  ['Lymphatic vessels of testis', 'Testis'],
  ['Lumbar lymphatic vessels', 'Kidneys and the back wall of the belly'],
  ['Lymphatic vessels of intestines', 'Bowel'],
  ['Lymphatic vessels of stomach, liver and spleen', 'Stomach, liver and spleen'],
  ['Superficial lymphatic vessels of head and neck', 'Scalp and face'],
  ['Deep lymphatic vessels of head and neck', 'Mouth, throat and deep neck'],
  ['Lymphatic vessels of lung', 'Lung'],
  ['Lymphatic vessels of mediastinum', 'Heart, windpipe and gullet'],
  ['Intercostal lymphatic vessels', 'Wall of the chest'],
]

export interface Area {
  name: string
  side?: Side
  /** how much of its lymph passes through, from 0 to 1, measured along the vessels of this body */
  share: number
}

export interface Drained {
  areas: Area[]
  /** every vessel whose lymph passes through, for drawing */
  parts: number[]
}

/** Lymph nodes among some parts */
export const nodesIn = (atlas: Atlas, parts: number[]) => parts.filter((i) => atlas.system[i] === 'lymph' && atlas.raw(i).f === undefined && !/^Spleen$|thymus|tonsil/.test(atlas.raw(i).n))

/** Nothing if the parts hold no nodes that anything drains through */
export function drained(atlas: Atlas, ways: Ways, parts: number[]): Drained | null {
  const nodes = nodesIn(atlas, parts)
  if (!nodes.length) return null
  const sides = (['l', 'r'] as const).filter((s) => nodes.some((i) => atlas.sideOf[i] !== (s === 'l' ? 2 : 1)))
  const past = ways.past(nodes, sides)
  const areas = [...past].flatMap(([i, share]): (Area & { at: number })[] => {
    if (share < 0.15) return []
    return AREAS.flatMap(([v, name, most = 1, only = atlas.sex], at) => (v === atlas.raw(i).n && only === atlas.sex ? [{ name, ...(atlas.sideOf[i] && { side: atlas.sideOf[i] === 1 ? 'l' as const : 'r' as const }), share: Math.min(share, most), at }] : []))
  })
  areas.sort((a, b) => Math.round((b.share - a.share) * 3) || a.at - b.at)
  return areas.length ? { areas: areas.map(({ at: _, ...a }) => a), parts: [...past].filter(([, s]) => s > 0.3).map(([i]) => i) } : null
}

/** The model shows typical paths, so a rough word says as much as a number would */
export const amount = (share: number) => (share > 0.95 ? 'all of it' : share > 0.6 ? 'most of it' : share > 0.3 ? 'part of it' : 'a little')
