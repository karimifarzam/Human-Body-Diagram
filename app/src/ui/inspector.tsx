// Everything about the structure in hand, and the control that makes a muscle contract or a joint turn.
import { useMemo, useRef } from 'react'
import { chooseWay, clear, focusVessel, openMovement, pump, select, sendSignal, theDirector, turnJoint, watchRole } from '../actions.ts'
import type { Entity, Kind } from '../body/atlas.ts'
import { drained, nodesIn } from '../case/drain.ts'
import { hasSignal } from '../flow/signal.ts'
import { useAtlas, useEntity } from './atlas.ts'
import { IDEAS } from './ideas.ts'
import { jointOf, least, movers, sideAt, turnAt, type Joint, type Way } from '../move/joints.ts'
import { MOVEMENTS } from '../move/library.ts'
import { roles } from '../move/roles.ts'
import { set, use, type Around } from '../store.ts'
import { texts } from '../texts.ts'
import { Areas } from './areas.tsx'
import { Choice, Fact, Go, Links, Range, SideChoice, useFrame } from './bits.tsx'
import { CloseIcon, PauseIcon, PlayIcon } from './icons.tsx'

/** Keeps ranges such as C1–C4 on one line */
const whole = (text: string) => text.replace(/–/g, '\u2060–\u2060')

export const TONE: Record<Kind, string> = {
  Muscle: 'var(--muscle)', 'Tendon and fascia': 'var(--tendon)', Fat: 'var(--fat)', Bone: 'var(--bone)', Joint: 'var(--joint)', Artery: 'var(--artery)', Vein: 'var(--vein)', Nerve: 'var(--nerve)', 'Brain and senses': 'var(--brain)', Heart: 'var(--muscle)', Organ: 'var(--organ)', Lymph: 'var(--lymph)', Skin: 'var(--skin)',
}

export const AROUND: { value: Around; name: string }[] = [{ value: 'solid', name: 'Solid' }, { value: 'clear', name: 'Clear' }, { value: 'hidden', name: 'Hidden' }]

export const useSelected = () => useEntity((s) => s.selected)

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

/** What makes the structure in hand work: a slider for the pull of a muscle or the turn of a joint */
export function Control({ e }: { e: Entity }) {
  const joint = jointOf(theDirector()!.stage.atlas, e)
  return e.muscle ? <Contraction e={e} /> : joint ? <Turning joint={joint} /> : null
}

/** Drag to contract the muscle; the body follows */
function Contraction({ e }: { e: Entity }) {
  const level = use((s) => s.contract)
  const pumping = use((s) => s.pumping)
  const change = useRef<HTMLSpanElement>(null)
  const role = roles(e.title)[0]
  const d = theDirector()!
  useFrame(() => {
    if (!change.current) return
    let words = 'Drag to see it work'
    if (level !== null) {
      const l = d.shorter()
      const off = Math.round((l?.share ?? 0) * 100), cm = Math.abs(l?.by ?? 0) * 100
      if (!l || !role) words = 'What it moves stays still here'
      else if (off === 0) words = level < 0.03 ? 'At its full length' : 'About as long as before'
      else words = `${Math.abs(off)}% ${off > 0 ? 'shorter' : 'longer'}, by ${cm < 1 ? `${Math.round(cm * 10)} mm` : `${cm.toFixed(1)} cm`}`
    }
    if (change.current.textContent !== words) change.current.textContent = words
  })
  const pct = Math.round((level ?? 0) * 100)
  return (
    <section className="contraction" aria-label="Contraction">
      <div className="contraction-row">
        <button className="play" onClick={pump} aria-label={pumping ? 'Pause' : `Contract ${e.title} again and again`}>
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

const useWay = (joint: Joint) => joint.ways[use((s) => Math.min(s.way, joint.ways.length - 1))]
const far = (w: Way, v: number) => (w.share ? `${Math.round(Math.abs(v) * 100)}%` : `${Math.round(Math.abs(v))}°`)

/** Drag to turn the joint about its pivot, to the end of its range either way */
function Turning({ joint }: { joint: Joint }) {
  const way = useWay(joint)
  const v = use((s) => s.turn)
  const pumping = use((s) => s.pumping)
  const lo = least(way), hi = way.up.to, k = way.share ? 100 : 1
  const now = v ?? 0
  const { turn } = turnAt(way, now)
  return (
    <section className="contraction" aria-label="Movement">
      <div className="ways">
        <h2>At {joint.name}</h2>
        {joint.ways.length > 1 && <Choice small label="Way it moves" value={way.name} onChange={(n) => chooseWay(joint.ways.findIndex((w) => w.name === n))} options={joint.ways.map((w) => ({ value: w.name, name: w.name }))} />}
      </div>
      <div className="contraction-row">
        <button className="play" onClick={pump} aria-label={pumping ? 'Pause' : `${turn.name}, again and again`}>
          {pumping ? <PauseIcon /> : <PlayIcon />}
        </button>
        <div className="contraction-body">
          <div className="contraction-read"><span>{turn.name}</span><b>{far(way, now)}</b></div>
          <Range
            label={`${way.name} at ${joint.name}`} value={Math.round(now * k)} min={lo * k} max={hi * k} from={0} tone="var(--joint)" text={`${turn.name}, ${far(way, now)}`}
            onChange={(x, free) => turnJoint(free && lo < 0 && Math.abs(x) < (hi - lo) * 0.022 ? 0 : x / k)}
          />
          {(way.down || !way.share) && <p className="ends"><span>{way.down?.name} {!way.share && far(way, lo)}</span><span>{way.up.name} {!way.share && far(way, hi)}</span></p>}
        </div>
      </div>
    </section>
  )
}

/** The muscles that turn the joint the way the slider points, and movements to watch it in */
function JointLinks({ joint }: { joint: Joint }) {
  const way = useWay(joint)
  const back = use((s) => (s.turn ?? 0) < 0)
  const side = use((s) => s.side)
  const { player, stage: { atlas } } = theDirector()!
  const { turn } = turnAt(way, back ? -1 : 1)
  const base = sideAt(way, back ? -1 : 1, side)
  const all = movers(way, turn, base)
  // A muscle that works on both sides at once is listed once
  const crew = all.filter((p) => p.side === base || !all.some((q) => q.unit === p.unit && q.side === base))
  const seen = [...new Set(joint.ways.flatMap((w) => [w.up.by, w.down?.by]))].flatMap((id) => MOVEMENTS.find((m) => m.id === id) ?? [])
  return (
    <>
      <Links title={`Muscles for ${lower(turn.name)}`}>
        {crew.flatMap((p) => {
          const [i] = player.crew(p)
          return i === undefined ? [] : [<Go key={`${p.unit}${p.side}`} onClick={() => select(atlas.of(i)!, { side: p.side })} note={<Share value={p.weight} />}>{p.unit}{p.side !== base && ` (${p.side === 'l' ? 'left' : 'right'})`}</Go>]
        })}
      </Links>
      <Links title="Watch it move">{seen.map((m) => <Go key={m.id} onClick={() => openMovement(m, side)}>{m.name}</Go>)}</Links>
    </>
  )
}

export function Inspector({ peek }: { peek?: boolean }) {
  const e = useSelected()
  if (!e) return null
  return (
    <article className="inspector" key={e.index}>
      <Heading e={e} />
      <Control e={e} />
      {!peek && <Details e={e} />}
    </article>
  )
}

export function Details({ e }: { e: Entity }) {
  const side = use((s) => s.side)
  const around = use((s) => s.around)
  use((s) => s.texts)
  const { atlas, ways } = theDirector()!.stage
  const m = e.muscle
  const made = useMemo(() => (e.group || e.kind === 'Organ' || e.kind === 'Lymph' ? atlas.members(e) : []), [atlas, e])
  const nodes = useMemo(() => {
    const own = e.kind === 'Lymph' && ways ? nodesIn(atlas, atlas.ids(e, side)) : []
    return own.length ? drained(atlas, ways!, own) : null
  }, [atlas, ways, e, side])
  const joint = jointOf(atlas, e)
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
          {m.o && <Fact name="Starts at"><i className="dot" style={{ background: 'var(--origin)' }} />{whole(m.o)}</Fact>}
          {m.i && <Fact name="Ends at"><i className="dot" style={{ background: 'var(--insertion)' }} />{whole(m.i)}</Fact>}
          {m.v && <Fact name="Nerve">{whole(m.v)}{hasSignal(atlas, e) && <Go onClick={() => sendSignal(e, side)}>Follow the signal</Go>}</Fact>}
          {!!m.a?.length && <Fact name="Blood">{m.a.map(([n, id]) => id >= 0 ? <Go key={n} onClick={() => focusVessel(atlas.of(id)!, side)}>{n}</Go> : <span key={n} className="plain">{n}</span>)}</Fact>}
        </dl>
      )}
      {work.length > 0 && <Links title="Watch it move">{work.slice(0, 6).map((r) => <Go key={r.movement.id} onClick={() => watchRole(r, e, side)} note={<Share value={r.weight} />}>{r.movement.name}</Go>)}</Links>}
      {joint && <JointLinks joint={joint} />}
      {atlas.carries(e) && <Go onClick={() => focusVessel(e, side)}>{e.kind === 'Lymph' ? 'Follow the lymph back to the blood' : e.kind === 'Vein' ? 'Follow the blood back to the heart' : 'Follow the blood from the heart'}</Go>}
      {nodes && <section className="fate"><h2>What drains through here</h2><Areas list={nodes.areas} tone="var(--lymph)" /></section>}
      {made.length > 1 && <Links title="Made up of">{made.map((x) => <Go key={x.index} onClick={() => select(x, { side })}>{x.title}</Go>)}</Links>}
      {driven.length > 0 && <Links title="Muscles it drives">{driven.map((x) => <Go key={x.index} onClick={() => select(x, { side })}>{x.title}</Go>)}</Links>}
      {attached.length > 0 && <Links title="Muscles attached">{attached.map((x) => <Go key={x.index} onClick={() => select(x, { side })}>{x.title}</Go>)}</Links>}
      {over.length > 0 && m && <Links title="Covered by">{over.map((x) => <Go key={x.index} onClick={() => select(x, { side, around: 'solid' })}>{x.title}</Go>)}</Links>}
      {e.variable && <p className="quiet">Not everyone has this structure.</p>}
    </div>
  )
}

const Share = ({ value }: { value: number }) => <i className="share" style={{ '--v': value } as React.CSSProperties} />

export function Suggestions() {
  const system = use((s) => s.shown.at(-1) ?? 'muscle')
  const atlas = useAtlas()
  if (!atlas) return null
  const { title, say, hers, list } = IDEAS[system]
  return (
    <section className="suggestions">
      <h2>{title}</h2>
      <p className="say">{atlas.sex === 'female' && hers ? `${hers} ${say}` : say}</p>
      <ul>
        {list.map(([n, why]) => {
          const e = atlas.named(n)
          return e && <li key={n}><button className="suggestion" onClick={() => select(e)}><b>{e.title}</b><span>{why}</span></button></li>
        })}
      </ul>
      <button className="text-button" onClick={() => set({ asking: true })}>See a medical report on the body</button>
    </section>
  )
}
