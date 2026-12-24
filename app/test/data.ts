import { readFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'
import { Atlas, type Content, type Manifest } from '../src/body/atlas.ts'

const read = <T>(name: string): T => JSON.parse(gunzipSync(readFileSync(new URL(`../public/atlas/${name}.bin`, import.meta.url))).toString()) as T

export const man = read<Manifest>('atlas')
export const content = read<Content>('content')
export const about = read<Record<string, { l?: string; t?: string; u?: string }>>('about')
export const atlas = new Atlas(man, content)
