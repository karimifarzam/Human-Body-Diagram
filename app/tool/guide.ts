// The guide in its two forms: for assistants that run the tool, and for those that write the link by hand.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Atlas, Kind } from '../src/body/atlas.ts'
import { LISTS } from './say.ts'

export const SITE = process.env.HUMAN_BODY_SITE || 'https://farzamkarimi.com/projects/human-body/'

export const text = (f: string) => readFileSync(join(import.meta.dirname, f), 'utf8')

/** Groups of nodes, pieces of organs and places on bones: what a report means more often than a whole structure */
export function names(atlas: Atlas): string {
  const { places, sets } = atlas.content, by = new Map<string, string[]>()
  for (const p of places) if (!/nerve root$/.test(p.n)) by.set(p.on, [...(by.get(p.on) ?? []), p.n])
  const kind = (k: Kind) => sets.filter((s) => atlas.named(s.n)!.kind === k).map((s) => s.n)
  const pieces = atlas.entities.filter((e) => e.piece).map((e) => e.title).sort((a, b) => a.localeCompare(b, 'en', { numeric: true })).filter((n) => !/^Segment/.test(n))
  return [
    `- Lymph nodes: ${kind('Lymph').join(', ')}, External iliac nodes, Internal iliac nodes, Obturator nodes, Inguinal nodes, Popliteal nodes, Mediastinal lymph nodes, station 4R, station 7, Ileocolic nodes, Superior mesenteric nodes, Coeliac nodes`,
    `- Organs in pieces: ${[...pieces, ...kind('Organ')].join(', ')}, Segment I of liver to Segment VIII of liver, Caecum, Ascending colon, Transverse colon, Descending colon, Sigmoid colon, Rectum, Superior lobe of left lung, Middle lobe of right lung`,
    '- Spine: C1 to L5, Sacrum, discs such as C5/C6 disc and L5/S1 disc, nerve roots such as C6 nerve root and S1 nerve root',
    ...[...by].map(([on, l]) => `- On the ${on.replace(' muscle', '').toLowerCase().replace('axis (c2)', 'axis (C2)')}: ${l.join(', ')}`),
  ].join('\n')
}

/** `what`: the parts of the guide to keep. `tgz`: address of the packed tool. */
export const guide = (what: 'tool' | 'link', atlas: Atlas, tgz = '') => text('guide.md')
  .replace(/\{\{(\w+)\}\}\n?([^]*?)\{\{\/\1\}\}\n?/g, (_, k: string, inside: string) => (k === what ? inside : ''))
  .replace('{NAMES}', names(atlas)).replace('{LISTS}', LISTS.map(([f, title]) => `[${title.toLowerCase()}](${SITE}names/${f}.txt)`).join(', '))
  .replaceAll('{SITE}', SITE).replaceAll('{TGZ}', tgz).replace(/\n{3,}/g, '\n\n').trim() + '\n'

export const skill = (atlas: Atlas) => text('skill.md').replaceAll('{SITE}', SITE) + guide('tool', atlas).replace(/^# .*\n+/, '')
