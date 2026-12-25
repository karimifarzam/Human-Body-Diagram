// Search: find any structure or movement by its everyday, English or Latin name.
import { Autocomplete } from '@base-ui/react/autocomplete'
import { Dialog } from '@base-ui/react/dialog'
import { useEffect, useMemo, useRef, useState } from 'react'
import { focusVessel, openMovement, select, sendSignal, theDirector } from '../actions.ts'
import { wordFor } from '../body/atlas.ts'
import { Search, type Hit } from '../body/search.ts'
import { MOVEMENTS } from '../move/library.ts'
import { get, set, use } from '../store.ts'
import { texts } from '../texts.ts'
import { useAtlas } from './atlas.ts'
import { SearchIcon } from './icons.tsx'
import { FAMOUS, TRY } from './ideas.ts'
import { TONE } from './inspector.tsx'

/** Not a structure, but what someone may well look for here */
type Row = Hit | { type: 'report' }
const REPORT: Row = { type: 'report' }
const ABOUT_REPORT = /\b(medical|report|results?|diagnos\w*|surger\w*|surgical|operation|scan|biops\w*|patholog\w*|mri|cancer|tumou?r|assistant|claude|chatgpt|codex|gemini)\b/i

const nameOf = (h: Row) => (h.type === 'entity' ? h.entity.title : h.type === 'movement' ? h.movement.name : 'See a medical report on the body')
const keyOf = (h: Row) => (h.type === 'entity' ? `e${h.entity.index}${h.only ?? ''}` : h.type === 'movement' ? `m${h.movement.id}` : 'report')

export function openHit(h: Row) {
  if (h.type === 'report') return set({ asking: true })
  if (h.type === 'movement') return openMovement(h.movement)
  const mode = get().mode
  // Searching from the blood or signal view stays there when that is what the structure is about
  if (mode === 'blood' && theDirector()!.stage.atlas.carries(h.entity)) return focusVessel(h.entity)
  if (mode === 'signals' && h.entity.muscle) return sendSignal(h.entity)
  select(h.entity)
}

export default function SearchDialog() {
  const open = use((s) => s.search)
  const ready = use((s) => s.loaded >= 0 && theDirector() !== null)
  const known = use((s) => s.texts)
  const [query, setQuery] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const atlas = useAtlas()
  // The list of names is made when someone first looks for one
  const asked = useRef(false)
  asked.current ||= open
  const engine = useMemo(() => (ready && atlas && asked.current ? new Search(atlas, FAMOUS, theDirector()!.stage.atlasOf(atlas.sex === 'male' ? 'female' : 'male')) : null), [ready, atlas, asked.current])
  useEffect(() => {
    if (known) engine?.latin((e) => texts.get(e.name)?.l)
  }, [known, engine])
  const hits = useMemo<Row[]>(() => {
    if (!engine) return []
    if (query.trim()) return [...(ABOUT_REPORT.test(query) ? [REPORT] : []), ...engine.find(query)]
    return [...TRY.flatMap((n): Hit[] => (atlas?.named(n) ? [{ type: 'entity', entity: atlas.named(n)! }] : [])), ...['walk', 'squat', 'raise-side'].map((id): Hit => ({ type: 'movement', movement: MOVEMENTS.find((m) => m.id === id)! })), REPORT]
  }, [engine, query, known])
  const pick = (h: Row) => {
    set({ search: false })
    setQuery('')
    openHit(h)
  }
  return (
    <Dialog.Root open={open} onOpenChange={(o) => set({ search: o })}>
      <Dialog.Portal>
        <Dialog.Backdrop className="veil" />
        <Dialog.Popup className="palette" aria-label="Search the body" initialFocus={input}>
          <Autocomplete.Root inline open items={hits} filter={null} value={query} onValueChange={(v, d) => d.reason !== 'item-press' && setQuery(v)} itemToStringValue={nameOf} autoHighlight="always" keepHighlight>
            <label className="palette-input">
              <SearchIcon />
              <Autocomplete.Input ref={input} placeholder="Search muscles, bones, movements" aria-label="Search" enterKeyHint="go" spellCheck={false} />
              <Dialog.Close className="palette-close">Close</Dialog.Close>
            </label>
            <Autocomplete.Empty className="palette-empty">
              {query.trim() && hits.length === 0 ? <>Nothing called “{query.trim()}”. Try an everyday name such as shoulder blade, or part of a word.</> : null}
            </Autocomplete.Empty>
            <Autocomplete.List className="palette-list">
              {(h: Row) => (
                <Autocomplete.Item key={keyOf(h)} value={h} className="hit" onClick={() => pick(h)}>
                  <i className="dot" style={{ background: h.type === 'entity' ? TONE[h.entity.kind] : 'var(--t2)' }} />
                  <span className="hit-name">{nameOf(h)}{h.type === 'entity' && h.why && <small>{h.why}</small>}</span>
                  <span className="hit-kind">{h.type === 'report' ? 'From your assistant' : h.type === 'movement' ? 'Movement' : `${h.entity.group ? `Group of ${plural(h.entity.kind)}` : wordFor(h.entity)}${h.only ? `, ${h.only} body` : ''}`}</span>
                </Autocomplete.Item>
              )}
            </Autocomplete.List>
          </Autocomplete.Root>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  )
}

const plural = (k: string) => ({ Muscle: 'muscles', Bone: 'bones', Joint: 'joints', Artery: 'arteries', Vein: 'veins', Nerve: 'nerves', Organ: 'organs' })[k] ?? 'structures'
