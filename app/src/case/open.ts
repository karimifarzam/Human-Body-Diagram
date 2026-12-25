// Opens the report that a link holds, and puts it away again.
import { showBody, theDirector } from '../actions.ts'
import type { Sex } from '../body/atlas.ts'
import type { Director } from '../director.ts'
import { get, set, STILL, watch } from '../store.ts'
import { bringTexts, texts } from '../texts.ts'
import { drained } from './drain.ts'
import { plain, read, type Case } from './format.ts'
import { Names } from './names.ts'
import { misfit, resolve } from './resolve.ts'
import { around, ReportScene, type Report } from './scene.ts'

let scene: ReportScene | null = null
/** Nothing while a picture that was lost is being drawn again */
export const theScene = () => (scene?.d === theDirector() ? scene : null)

const BROKEN: Case = {
  title: 'This link is not complete', when: 'now', items: [],
  note: 'Part of the text behind “case=” is missing or was changed on the way, as some apps do with long links. Copy the whole link again, or ask your assistant for a new one.',
}

/** What a case speaks of, on one of the two bodies */
function find(d: Director, value: Case, body: Sex) {
  const atlas = d.stage.atlasOf(body), names = new Names(atlas)
  if (get().texts) names.latin((e) => texts.get(e.name)?.l)
  const { items, snags } = resolve(value, names, atlas)
  return { body, items, misfit: misfit({ items, snags }), missing: [...new Set(snags.filter((s) => s.kind === 'unknown').map((s) => s.part))] }
}

/** On the body that the case is about, or else on the one that suits it better */
function where(d: Director, value: Case) {
  const { body } = get(), first = find(d, value, value.body ?? body)
  if (value.body || !first.misfit) return first
  const other = find(d, value, body === 'male' ? 'female' : 'male')
  return other.misfit < first.misfit ? other : first
}

/** With what the removal of nodes does to the parts that drain through them. The body has to be on show for that. */
function reportOf(d: Director, value: Case, found: ReturnType<typeof find>, link: string): Report {
  const out = found.items.filter((i) => i.state === 'removed' && !i.spot && !i.size).flatMap((i) => i.parts), { atlas, ways } = d.stage
  return { case: value, ...found, link, drained: ways && out.length ? drained(atlas, ways, out) : null }
}

/** `hash`: the part of an address after the # */
export async function openReport(hash: string) {
  const d = theDirector()
  if (!d) return
  let value = BROKEN
  try {
    value = (await read(hash))?.value ?? BROKEN
  } catch { /* told in the panel */ }
  let found = where(d, value)
  if (found.missing.length && !get().texts) {
    // Perhaps it is a Latin name, and these are still on their way
    await bringTexts().catch(() => {})
    found = where(d, value)
  }
  if (!(await showBody(found.body))) found = find(d, value, get().body)
  if (d === theDirector()) show(d, reportOf(d, value, found, hash.replace(/^#/, '')))
}

function show(d: Director, report: Report) {
  scene?.close()
  d.guest = scene = new ReportScene(d, report)
  const shown = report.items.length ? around(d, report.items) : get().shown
  set({ mode: 'explore', report, after: false, finding: null, selected: null, ...STILL, solo: null, search: false, peel: 0, shown, around: 'clear' })
  scene.colours()
  d.draw()
  if (report.items.length) scene.frame()
}

export function closeReport() {
  scene?.close()
  scene = null
  const d = theDirector()
  if (d) d.guest = null
  set({ report: null, after: false, finding: null, selected: null, ...STILL, shown: ['muscle'], around: 'solid' })
  d?.draw()
  d?.stage.home()
}

/** Take one finding in hand, or put it down */
export function point(n: number | null) {
  set({ finding: n, selected: null, ...STILL })
  const i = n === null ? undefined : get().report?.items[n]
  theScene()?.frame(i)
}

/** The same report on the other body, which the person has just turned to */
function turn(d: Director, { case: value }: Report) {
  const { body } = get()
  const report = reportOf(d, value, find(d, value, body), plain({ ...value, body }))
  scene?.close()
  d.guest = scene = new ReportScene(d, report)
  set({ report, finding: null })
  d.draw()
}

let before: { shown: ReturnType<typeof get>['shown']; around: ReturnType<typeof get>['around']; peel: number } | null = null
watch((now, was) => {
  if (!now.report) {
    before = null
    return
  }
  // A structure that was looked up on the way leaves the report as it was
  if (now.selected !== null && was.selected === null) before = { shown: was.shown, around: was.around, peel: was.peel }
  else if (now.selected === null && was.selected !== null && before) {
    const back = before
    before = null
    if (now.mode === 'explore') set(back)
  }
  // The picture was lost and has been drawn again by a new director
  const d = theDirector()
  if (now.round !== was.round && d) {
    d.guest = scene = new ReportScene(d, now.report)
    d.draw()
  } else if (now.body !== was.body && now.body !== now.report.body && d) turn(d, now.report)
})
