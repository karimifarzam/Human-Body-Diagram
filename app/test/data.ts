import { join } from 'node:path'
import type { Entity } from '../src/body/atlas.ts'
import { openBodies } from '../tool/data.ts'

/** Both bodies, as the tool opens them */
export const bodies = openBodies(join(import.meta.dirname, '../public/atlas'))
export const { atlas } = bodies.male
export const { man, content } = atlas
export const ways = await bodies.male.ways()
/** The female body */
export const her = bodies.female
export const herWays = await her.ways()
/** Latin and description by the name in the atlas */
export const about = (name: string) => bodies.male.about({ name, title: name } as Entity)
