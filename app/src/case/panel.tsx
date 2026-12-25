// A medical report in plain words, beside the body it is drawn on.
import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { select } from '../actions.ts'
import { set, use, type Around } from '../store.ts'
import { texts } from '../texts.ts'
import { Areas } from '../ui/areas.tsx'
import { Choice } from '../ui/bits.tsx'
import { BackIcon, CloseIcon, NextIcon } from '../ui/icons.tsx'
import { AROUND, TONE } from '../ui/inspector.tsx'
import { STATES, type Case, type Fate } from './format.ts'
import { closeReport, point } from './open.ts'
import type { Item } from './resolve.ts'

const FATES: Record<Fate, Record<Case['when'], string>> = {
  removed: { planned: 'Will be removed', done: 'Was removed', now: 'Missing' },
  repaired: { planned: 'Will be repaired or replaced', done: 'Was repaired or replaced', now: 'Repaired or replaced' },
  affected: { planned: 'Affected', done: 'Affected', now: 'Affected' },
  risk: { planned: 'Close by', done: 'Close by', now: 'Close by' },
  landmark: { planned: 'For orientation', done: 'For orientation', now: 'For orientation' },
}
const SIDE = { l: 'left', r: 'right', both: 'both sides' }

const toneOf = (i: Item) => (i.state === 'landmark' ? TONE[i.entity.kind] : `var(--${i.state})`)
const cm = (n: number) => (n < 1 ? `${Math.round(n * 10)} mm` : `${Math.round(n * 10) / 10} cm`)
/** In the middle of a sentence. Names of people and vertebrae keep their capitals. */
const inner = (s: string) => (/^(.[A-Z0-9/]|Achilles|Eustachian|Meckel)/.test(s) ? s : s[0].toLowerCase() + s.slice(1))
/** Where and how big: whatever the name in front does not say yet */
function where(i: Item): string {
  const side = i.side && !/\b(left|right)\b/i.test(i.title) ? i.side : null
  const place = i.label ? `${side === 'l' || side === 'r' ? `${SIDE[side]} ` : ''}${inner(i.title)}${side === 'both' ? ', both sides' : ''}` : side ? SIDE[side] : ''
  return [place, i.size && cm(i.size)].filter(Boolean).join(', ')
}
const inOrder = (items: Item[]) => STATES.flatMap((f) => items.filter((i) => i.state === f))

export function ReportHeading() {
  const r = use((s) => s.report)
  const after = use((s) => s.after)
  if (!r) return null
  const { when } = r.case
  return (
    <>
      <header className="heading">
        <h1>{r.case.title}</h1>
        <button className="icon-button" onClick={closeReport} aria-label="Close the report"><CloseIcon /></button>
      </header>
      {r.items.some((i) => i.state === 'removed') && (
        <Choice
          label="Point in time" value={after ? 'after' : 'before'} onChange={(v) => set({ after: v === 'after' })}
          options={[{ value: 'before', name: when === 'planned' ? 'Now' : 'Before' }, { value: 'after', name: when === 'planned' ? 'Afterwards' : 'Now' }]}
        />
      )}
    </>
  )
}

export function ReportDetails() {
  const r = use((s) => s.report)
  const after = use((s) => s.after)
  const around = use((s) => s.around)
  if (!r) return null
  return (
    <div className="details report">
      {r.case.note && <p className="say told">{r.case.note}</p>}
      {STATES.map((f) => {
        const own = r.items.filter((i) => i.state === f)
        return own.length > 0 && (
          <section key={f} className="fate">
            <h2>{FATES[f][r.case.when]}</h2>
            <ul>{own.map((i) => <Finding key={i.n} i={i} gone={after && r.leaving.has(i)} />)}</ul>
          </section>
        )
      })}
      {r.drained && (
        <section className="fate">
          <h2>{after ? 'Lymph from here has lost its usual way' : 'What drains through these nodes'}</h2>
          <Areas list={r.drained.areas} tone={after ? 'var(--affected)' : 'var(--lymph)'} />
          {after && <p className="quiet">It has to find other ways now. Where it cannot, fluid stays in the tissue and the area swells, which is called lymphoedema. Your team can say how likely that is for you, and what helps against it.</p>}
        </section>
      )}
      {r.missing.length > 0 && <p className="quiet">Not in this body: {r.missing.join(', ')}.</p>}
      {r.items.length > 0 && (
        <>
          <div className="labelled"><span>Around it</span><Choice<Around> small label="What surrounds it" value={around} onChange={(v) => set({ around: v })} options={AROUND} /></div>
          <Share />
          <p className="quiet">This is a typical body, not yours. How many nodes and vessels there are and where they lie differs from person to person. The names, colours and notes come from whoever made this link. This is no medical advice, so ask your doctor what applies to you.</p>
        </>
      )}
    </div>
  )
}

/** One structure of the report. In hand, it is outlined on the body, and explained here. */
function Finding({ i, gone }: { i: Item; gone: boolean }) {
  const open = use((s) => s.finding === i.n)
  const row = useRef<HTMLLIElement>(null)
  useEffect(() => {
    if (open) row.current?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  }, [open])
  return (
    <li ref={row} className="finding" style={{ '--tone': toneOf(i) } as CSSProperties} data-gone={gone || undefined}>
      <button aria-expanded={open} onClick={() => point(open ? null : i.n)}>
        <i className="dot" />
        <span><b>{i.label ?? i.title}</b> <small>{where(i)}</small></span>
      </button>
      {i.note && <p className="note">{i.note}</p>}
      {open && <div className="more-about"><About i={i} /></div>}
    </li>
  )
}

/** What the structure is and does, whatever the report says about it */
function About({ i }: { i: Item }) {
  use((s) => s.texts)
  const about = i.entity.muscle?.d ?? (texts.get(i.entity.name) ?? texts.get(i.entity.title))?.t
  return (
    <>
      {i.spot && 'ball' in i.spot && <p className="quiet">Part of the {inner(i.entity.title)}.</p>}
      {i.known && <p className="quiet">Anatomy books call it {inner(i.known)}.</p>}
      {about && <p className="say">{about}</p>}
      <button className="text-button" onClick={() => select(i.entity, { side: i.side === 'r' ? 'r' : 'l', around: 'clear' })}>More about it</button>
    </>
  )
}

/** A phone has room for one finding beside the body, and for a way to the next */
function OneFinding({ n }: { n: number }) {
  const r = use((s) => s.report)!
  const all = inOrder(r.items), at = all.findIndex((i) => i.n === n), i = all[at]
  const go = (by: number) => point(all[(at + by + all.length) % all.length].n)
  return (
    <article className="inspector one" style={{ '--tone': toneOf(i) } as CSSProperties}>
      <header className="heading">
        <h1>{i.label ?? i.title}</h1>
        {all.length > 1 && <button className="icon-button" onClick={() => go(-1)} aria-label="Previous finding"><BackIcon /></button>}
        {all.length > 1 && <button className="icon-button" onClick={() => go(1)} aria-label="Next finding"><NextIcon /></button>}
        <button className="icon-button" onClick={() => point(null)} aria-label="Back to the report"><CloseIcon /></button>
      </header>
      <p className="fate-line"><i className="dot" />{FATES[i.state][r.case.when]}<small>{where(i)}</small></p>
      <div className="details report">
        {i.note && <p className="say told">{i.note}</p>}
        <About i={i} />
      </div>
    </article>
  )
}

function Share() {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const t = setTimeout(() => setCopied(false), 2200)
    return () => clearTimeout(t)
  }, [copied])
  const r = use((s) => s.report)
  return (
    <button className="text-button" onClick={() => void navigator.clipboard?.writeText(`${location.origin}${location.pathname}#${r?.link}`).then(() => setCopied(true), () => {})}>
      <span aria-live="polite">{copied ? 'Link copied' : 'Copy the link to this view'}</span>
    </button>
  )
}

export default function ReportPanel({ narrow }: { narrow?: boolean }) {
  const finding = use((s) => s.finding)
  if (narrow && finding !== null) return <OneFinding n={finding} />
  return <article className="inspector"><ReportHeading /><ReportDetails /></article>
}
