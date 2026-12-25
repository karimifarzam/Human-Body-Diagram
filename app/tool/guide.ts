// The guide in its three forms: for assistants that run the tool, for those that write the link by hand, and for
// agents that are connected.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Atlas, Kind, Sex } from '../src/body/atlas.ts'
import { otherOf, type Bodies } from './data.ts'
import { LISTS } from './say.ts'

export const SITE = process.env.HUMAN_BODY_SITE || 'https://farzamkarimi.com/projects/human-body/'

export const text = (f: string) => readFileSync(join(import.meta.dirname, f), 'utf8')

const inOrder = (l: string[]) => l.sort((a, b) => a.localeCompare(b, 'en', { numeric: true }))

/** What a surgeon may take out that only one of the bodies has */
function own(bodies: Bodies, sex: Sex): string {
  const { atlas } = bodies[sex], other = bodies[otherOf(sex)].atlas
  const list = atlas.entities.filter((e) => e.kind === 'Organ' && !other.bySlug.has(e.slug) && !/taenia|canal of|^(Uterine|Vaginal)|genital/i.test(e.title)).map((e) => e.title)
  return inOrder([...new Set(list)]).join(', ')
}

/** Groups of nodes, pieces of organs and places on bones: what a report means more often than a whole structure */
export function names(bodies: Bodies): string {
  const { atlas } = bodies.male, { places } = atlas.content, by = new Map<string, string[]>()
  for (const p of places) if (!/nerve root$/.test(p.n)) by.set(p.on, [...(by.get(p.on) ?? []), p.n])
  const kind = (a: Atlas, k: Kind) => a.entities.filter((e) => e.set && e.kind === k).map((e) => e.title)
  const pieces = inOrder(atlas.entities.filter((e) => e.piece).map((e) => e.title)).filter((n) => !/^Segment/.test(n))
  return [
    `- Lymph nodes: ${kind(atlas, 'Lymph').join(', ')}, External iliac nodes, Internal iliac nodes, Obturator nodes, Inguinal nodes, Popliteal nodes, Mediastinal lymph nodes, station 4R, station 7, Ileocolic nodes, Superior mesenteric nodes, Coeliac nodes`,
    `- Organs in pieces: ${[...pieces, ...kind(atlas, 'Organ')].join(', ')}, Segment I of liver to Segment VIII of liver, Caecum, Ascending colon, Transverse colon, Descending colon, Sigmoid colon, Rectum, Superior lobe of left lung, Middle lobe of right lung`,
    `- Only in the female body: ${own(bodies, 'female')}`,
    `- Only in the male body: ${own(bodies, 'male')}`,
    '- Spine: C1 to L5, Sacrum, discs such as C5/C6 disc and L5/S1 disc, nerve roots such as C6 nerve root and S1 nerve root',
    ...[...by].map(([on, l]) => `- On the ${on.replace(' muscle', '').toLowerCase().replace('axis (c2)', 'axis (C2)')}: ${l.join(', ')}`),
  ].join('\n')
}

/** `what`: the parts of the guide to keep, for assistants that run commands, write links by hand, or are connected. `tgz`: address of the packed tool. */
export const guide = (what: 'tool' | 'link' | 'agent', bodies: Bodies, tgz = '', printed = false) => text('guide.md')
  .replace(/\{\{print\}\}\n([^]*?)\{\{\/print\}\}\n/, (_, inside: string) => (printed ? inside : ''))
  .replace(/\{\{(\w+)\}\}\n?([^]*?)\{\{\/\1\}\}\n?/g, (_, k: string, inside: string) => (k === what ? inside : ''))
  .replace('{NAMES}', names(bodies)).replace('{LISTS}', LISTS.map(([f, title]) => `[${title.toLowerCase()}](${SITE}names/${f}.txt)`).join(', '))
  .replaceAll('{SITE}', SITE).replaceAll('{TGZ}', tgz).replace(/\n{3,}/g, '\n\n').trim() + '\n'

export const skill = (bodies: Bodies) => text('skill.md').replaceAll('{SITE}', SITE) + guide('tool', bodies).replace(/^# .*\n+/, '')
