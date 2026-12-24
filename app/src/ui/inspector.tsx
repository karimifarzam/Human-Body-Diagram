// Everything about the structure in hand, and the control that makes a muscle contract.
import { useEffect, useRef, useState } from 'react'
import { clear, focusVessel, select, sendSignal, theDirector, watchRole } from '../actions.ts'
import type { Entity, Kind } from '../body/atlas.ts'
import { hasSignal } from '../flow/signal.ts'
import { roles } from '../move/roles.ts'
import { set, use, type Around } from '../store.ts'
import { texts } from '../texts.ts'
import { Choice, Fact, Go, Range, SideChoice, useFrame } from './bits.tsx'
import { CloseIcon, PauseIcon, PlayIcon } from './icons.tsx'

export const TONE: Record<Kind, string> = {
  Muscle: 'var(--muscle)', 'Tendon and fascia': 'var(--tendon)', Bone: 'var(--bone)', Joint: 'var(--joint)', Artery: 'var(--artery)', Vein: 'var(--vein)', Nerve: 'var(--nerve)', 'Brain and senses': 'var(--brain)', Heart: 'var(--muscle)', Organ: 'var(--organ)', Lymph: 'var(--lymph)', Skin: 'var(--skin)',
}

const AROUND: { value: Around; name: string }[] = [{ value: 'solid', name: 'Solid' }, { value: 'clear', name: 'Clear' }, { value: 'hidden', name: 'Hidden' }]

export function useSelected(): Entity | null {
  const i = use((s) => s.selected)
  return i === null ? null : theDirector()?.stage.atlas.entities[i] ?? null
}

export function Heading({ e, close = true }: { e: Entity; close?: boolean }) {
  use((s) => s.texts)
  const about = texts.get(e.name) ?? texts.get(e.title)
  return (
    <header className="heading">
      <div>
        <h1>{e.title}</h1>
        {about?.l && about.l !== e.title && <p className="latin" lang="la">{about.l.replace(/^\(|\)$/g, '')}</p>}
      </div>
      {close && <button className="icon-button" onClick={clear} aria-label={`Close ${e.title}`}><CloseIcon /></button>}
    </header>
  )
}

/** Drag to contract the muscle; the body follows */
export function Contraction({ e }: { e: Entity }) {
  const level = use((s) => s.contract)
  const pumping = use((s) => s.pumping)
  const change = useRef<HTMLSpanElement>(null)
  const role = roles(e.title)[0]
  const side = use((s) => s.side)
  const d = theDirector()!
  useFrame(() => {
    if (!change.current) return
    const l = d.player.length(d.stage.atlas.ids(e, side))
    let words = 'Drag to see it work'
    if (level !== null && l) {
      const off = Math.round((1 - l.ratio) * 100)
      const cm = Math.abs(l.rest * (1 - l.ratio) * 100)
      words = off === 0 ? 'At its resting length' : `${Math.abs(off)}% ${off > 0 ? 'shorter' : 'longer'}, by ${cm < 1 ? `${Math.round(cm * 10)} mm` : `${cm.toFixed(1)} cm`}`
    } else if (level !== null) words = 'It moves soft tissue rather than a joint'
    if (change.current.textContent !== words) change.current.textContent = words
  })
  const pct = Math.round((level ?? 0) * 100)
  return (
    <section className="contraction" aria-label="Contraction">
      <div className="contraction-row">
        <button className="play" onClick={() => set(pumping ? { pumping: false } : { pumping: true, contract: level ?? 0 })} aria-label={pumping ? 'Pause' : `Contract ${e.title} again and again`}>
          {pumping ? <PauseIcon /> : <PlayIcon />}
        </button>
        <div className="contraction-body">
          <div className="contraction-read"><span>Contraction</span><b>{pct}%</b></div>
          <Range label={`Contraction of ${e.title}`} value={pct} onChange={(v) => set({ contract: v / 100, pumping: false })} text={`${pct} percent`} tone="var(--muscle)" />
        </div>
      </div>
      <p className="quiet"><span ref={change} />{role && level !== null && <> while you {lower(role.movement.name)}</>}</p>
    </section>
  )
}

const lower = (s: string) => s[0].toLowerCase() + s.slice(1)

export function Inspector({ peek }: { peek?: boolean }) {
  const e = useSelected()
  if (!e) return null
  return (
    <article className="inspector" key={e.index}>
      <Heading e={e} />
      {e.muscle && <Contraction e={e} />}
      {!peek && <Details e={e} />}
    </article>
  )
}

export function Details({ e }: { e: Entity }) {
  const side = use((s) => s.side)
  const around = use((s) => s.around)
  use((s) => s.texts)
  const { atlas } = theDirector()!.stage
  const m = e.muscle
  const about = texts.get(e.name) ?? texts.get(e.title)
  const say = m?.d ?? about?.t
  const work = m ? roles(e.title) : []
  const over = atlas.over(e).slice(0, 6)
  const attached = e.kind === 'Bone' ? atlas.attached.get(e.name) ?? [] : []
  const key = e.kind === 'Nerve' ? Object.entries(atlas.content.routes).filter(([, r]) => r.p.some((i) => e.left.includes(i))).map(([k, r]) => [k, r.p.findIndex((i) => e.left.includes(i)) < r.own] as const) : []
  const driven = [...new Set(key.filter(([, own]) => own).flatMap(([k]) => atlas.movers.get(k) ?? []))].map((i) => atlas.entities[i])
  return (
    <div className="details">
      {say && <p className="say">{say}{about?.u && !m?.d && <> <a className="source" href={`https://en.wikipedia.org/wiki/${about.u}`} target="_blank" rel="noreferrer">Wikipedia</a></>}</p>}
      <div className="view-row">
        {atlas.paired(e) && <SideChoice value={side} onChange={(s) => select(e, { side: s })} />}
        <div className="labelled"><span>Around it</span><Choice small label="What surrounds it" value={around} onChange={(v) => set({ around: v })} options={AROUND} /></div>
      </div>
      {m && (
        <dl className="facts">
          {m.o && <Fact name="Starts at"><i className="dot" style={{ background: 'var(--origin)' }} />{m.o}</Fact>}
          {m.i && <Fact name="Ends at"><i className="dot" style={{ background: 'var(--insertion)' }} />{m.i}</Fact>}
          {m.v && <Fact name="Nerve">{m.v}{hasSignal(atlas, e) && <Go onClick={() => sendSignal(e, side)}>Follow the signal</Go>}</Fact>}
          {!!m.a?.length && <Fact name="Blood">{m.a.map(([n, id]) => id >= 0 ? <Go key={n} onClick={() => focusVessel(atlas.of(id)!, side)}>{n}</Go> : <span key={n} className="plain">{n}</span>)}</Fact>}
        </dl>
      )}
      {work.length > 0 && <Links title="Watch it move">{work.slice(0, 6).map((r) => <Go key={r.movement.id} onClick={() => watchRole(r, e, side)} note={<Share value={r.weight} />}>{r.movement.name}</Go>)}</Links>}
      {(e.kind === 'Artery' || e.kind === 'Vein') && <Go onClick={() => focusVessel(e, side)}>Follow the blood from the heart</Go>}
      {driven.length > 0 && <Links title="Muscles it drives">{driven.map((x) => <Go key={x.index} onClick={() => select(x, { side })}>{x.title}</Go>)}</Links>}
      {attached.length > 0 && <Links title="Muscles attached">{attached.map((x) => <Go key={x.index} onClick={() => select(x, { side })}>{x.title}</Go>)}</Links>}
      {over.length > 0 && m && <Links title="Covered by">{over.map((x) => <Go key={x.index} onClick={() => select(x, { side, around: 'solid' })}>{x.title}</Go>)}</Links>}
      {e.variable && <p className="quiet">Not everyone has this structure.</p>}
    </div>
  )
}

function Links({ title, children }: { title: string; children: React.ReactNode[] }) {
  const [all, setAll] = useState(false)
  const many = children.length > 7
  return (
    <section className="links">
      <h2>{title}</h2>
      {many && !all ? children.slice(0, 6) : children}
      {many && !all && <button className="more" onClick={() => setAll(true)}>Show {children.length - 6} more</button>}
    </section>
  )
}

const Share = ({ value }: { value: number }) => <i className="share" style={{ '--v': value } as React.CSSProperties} />

// Muscles that cannot be seen from outside, and why they are worth a look
const HIDDEN: [string, string][] = [
  ['Levator scapulae', 'Lifts the shoulder blade, under trapezius'],
  ['Psoas major', 'From the spine through the pelvis to the thigh'],
  ['Subscapularis', 'Between the shoulder blade and the ribs'],
  ['Diaphragm', 'The dome that draws every breath'],
  ['Piriformis', 'Deep in the buttock, beside the sciatic nerve'],
  ['Multifidus', 'Steadies the spine one joint at a time'],
  ['Tibialis posterior', 'Holds up the arch from behind the shin'],
  ['Lateral pterygoid', 'Pulls the jaw open from behind the cheekbone'],
]

export function Suggestions() {
  const d = theDirector()
  const [hover, setHover] = useState(false)
  useEffect(() => () => void hover, [hover])
  if (!d) return null
  return (
    <section className="suggestions" onPointerEnter={() => setHover(true)}>
      <h2>Under the surface</h2>
      <p className="say">Pick a muscle you cannot see from outside, or tap anything on the body.</p>
      <ul>
        {HIDDEN.map(([n, why]) => {
          const e = d.stage.atlas.named(n)
          return e && <li key={n}><button className="suggestion" onClick={() => select(e)}><b>{n}</b><span>{why}</span></button></li>
        })}
      </ul>
    </section>
  )
}
