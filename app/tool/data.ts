// The two bodies as the tool knows them: the names, texts and vessel lines that the app itself loads.
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { gunzipSync } from 'node:zlib'
import { MeshoptDecoder } from 'meshoptimizer/decoder'
import { Atlas, type Carry, type Content, type Entity, type Manifest, type Sex } from '../src/body/atlas.ts'
import { Search } from '../src/body/search.ts'
import { Names } from '../src/case/names.ts'
import { LINES, Ways } from '../src/flow/ways.ts'
import { FAMOUS } from '../src/ui/ideas.ts'
import { Shape, type ShapeFile } from './shape.ts'

type About = Record<string, { l?: string; t?: string; u?: string }>

export interface Body {
  atlas: Atlas
  names: Names
  search: Search
  about(e: Entity): { l?: string; t?: string } | undefined
  ways(): Promise<Ways>
  carry: Carry
  /** vessels, nerves and organs up to a centimetre from a part that has a surface, each with its distance in millimetres */
  near(part: number): [part: number, mm: number][]
}
export type Bodies = Record<Sex, Body>
export const SEXES: Sex[] = ['female', 'male']
export const otherOf = (s: Sex): Sex => (s === 'male' ? 'female' : 'male')

/** Each when it is first asked for */
const once = <T>(make: () => T) => {
  let it: { is: T } | undefined
  return () => (it ??= { is: make() }).is
}

/** `dir`: where the packs are */
export function openBodies(dir: string): Bodies {
  const unpack = (file: string) => gunzipSync(readFileSync(join(dir, file)))
  const json = <T>(file: string) => JSON.parse(unpack(file).toString()) as T
  const man = json<Manifest>('atlas.bin'), content = json<Content>('content.bin'), texts = json<About>('about.bin')
  const about = (e: Entity) => texts[e.name] ?? texts[e.title]
  const lines = once(async () => {
    await MeshoptDecoder.ready
    const { file, points, sizes } = man.lines, packed = unpack(file), out = new Uint8Array(points * LINES.reduce((a, b) => a + b))
    let from = 0, to = 0
    LINES.forEach((size, i) => {
      MeshoptDecoder.decodeVertexBuffer(out.subarray(to, to + size * points), points, size, packed.subarray(from, from + sizes[i]))
      from += sizes[i]
      to += size * points
    })
    return out
  })
  // Measured from surface to surface when the body is built: a list for him, and one for her
  const near = once(() => (existsSync(join(dir, 'near.bin')) ? json<[number, number[]][][]>('near.bin') : [[], []]).map((l) => new Map(l)))
  // Places are stored as they are in the man
  const shape = once(() => new Shape(man.shape as ShapeFile, unpack(man.shape.file)))
  const carry: Record<Sex, Carry> = {
    male: (p) => p.filter((_, i) => i % 4 < 3),
    female: (p) => {
      const out = new Float32Array((p.length / 4) * 3)
      for (let i = 0; i < p.length; i += 4) out.set(shape().at([p[i], p[i + 1], p[i + 2]], p[i + 3]), (i / 4) * 3)
      return out
    },
  }
  const make = (sex: Sex) => once((): Body => {
    const atlas = new Atlas(man, content, sex, sex === 'female' ? carry.female : undefined), names = new Names(atlas), search = new Search(atlas, FAMOUS)
    names.latin((e) => about(e)?.l)
    search.latin((e) => about(e)?.l)
    return { atlas, names, search, about, carry: carry[sex], ways: once(async () => new Ways(await lines(), atlas)), near: (part) => {
      const all = near()[sex === 'male' ? 0 : 1], own = all.get(part) ?? all.get(atlas.source[part]) ?? []
      return own.flatMap((q, i) => (i % 2 ? [] : [[q, own[i + 1]] as [number, number]]))
    } }
  })
  const male = make('male'), female = make('female')
  return { get male() { return male() }, get female() { return female() } }
}
