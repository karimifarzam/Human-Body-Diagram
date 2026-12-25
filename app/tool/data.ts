// The body as the tool knows it: the names, texts and vessel lines that the app itself loads.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { gunzipSync } from 'node:zlib'
import { MeshoptDecoder } from 'meshoptimizer/decoder'
import { Atlas, type Content, type Entity, type Manifest } from '../src/body/atlas.ts'
import { Search } from '../src/body/search.ts'
import { Names } from '../src/case/names.ts'
import { LINES, Ways } from '../src/flow/ways.ts'
import { FAMOUS } from '../src/ui/ideas.ts'

type About = Record<string, { l?: string; t?: string; u?: string }>

export interface Body { atlas: Atlas; names: Names; search: Search; about(e: Entity): { l?: string; t?: string } | undefined; ways(): Promise<Ways> }

/** `dir`: where the packs are */
export function openBody(dir: string): Body {
  const unpack = (file: string) => gunzipSync(readFileSync(join(dir, file)))
  const json = <T>(file: string) => JSON.parse(unpack(file).toString()) as T
  const atlas = new Atlas(json<Manifest>('atlas.bin'), json<Content>('content.bin'))
  const texts = json<About>('about.bin')
  const about = (e: Entity) => texts[e.name] ?? texts[e.title]
  const names = new Names(atlas), search = new Search(atlas, FAMOUS)
  names.latin((e) => about(e)?.l)
  search.latin((e) => about(e)?.l)
  return {
    atlas, names, search, about,
    async ways() {
      await MeshoptDecoder.ready
      const { file, points, sizes } = atlas.man.lines, packed = unpack(file), lines = new Uint8Array(points * LINES.reduce((a, b) => a + b))
      let from = 0, to = 0
      LINES.forEach((size, i) => {
        MeshoptDecoder.decodeVertexBuffer(lines.subarray(to, to + size * points), points, size, packed.subarray(from, from + sizes[i]))
        from += sizes[i]
        to += size * points
      })
      return new Ways(lines, atlas)
    },
  }
}
