// Opens the report that a link holds, and puts it away again.
import { theDirector } from '../actions.ts'
import { get, set, STILL, watch } from '../store.ts'
import { bringTexts, texts } from '../texts.ts'
import { drained } from './drain.ts'
import { read, type Case } from './format.ts'
import { Names } from './names.ts'
import { resolve } from './resolve.ts'
import { around, ReportScene, type Report } from './scene.ts'

let scene: ReportScene | null = null
/** Nothing while a picture that was lost is being drawn again */
export const theScene = () => (scene?.d === theDirector() ? scene : null)

const BROKEN: Case = {
  title: 'This link is not complete', when: 'now', items: [],
  note: 'Part of the text behind “case=” is missing or was changed on the way, as some apps do with long links. Copy the whole link again, or ask your assistant for a new one.',
}

/** `hash`: the part of an address after the # */
export async function openReport(hash: string) {
  const d = theDirector()
  if (!d) return
  const { atlas } = d.stage
  let value = BROKEN
  try {
    value = (await read(hash))?.value ?? BROKEN
  } catch { /* told in the panel */ }
  const names = new Names(atlas)
  let found = resolve(value, names, atlas)
  if (found.snags.some((s) => s.kind === 'unknown')) {
    // Perhaps it is a Latin name, and these are still on their way
    await bringTexts().catch(() => {})
    names.latin((e) => texts.get(e.name)?.l)
    found = resolve(value, names, atlas)
  }
  const { items, snags } = found
  const out = items.filter((i) => i.state === 'removed' && !i.spot && !i.size).flatMap((i) => i.parts)
  const report: Report = {
    case: value, items, link: hash.replace(/^#/, ''),
    missing: [...new Set(snags.filter((s) => s.kind === 'unknown').map((s) => s.part))],
    drained: d.stage.ways && out.length ? drained(atlas, d.stage.ways, out) : null,
  }
  show(report)
}

function show(report: Report) {
  const d = theDirector()!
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
  }
})
