// The line-up: nine small bodies, one per system. Tapping one shows it on the stage.
import { fixed } from '../body/files.ts'
import { SYSTEMS } from '../body/systems.ts'
import { setDepth, showSystem, depthOf, theDirector } from '../actions.ts'
import { set, use } from '../store.ts'
import { Range } from './bits.tsx'

export function Lineup({ short = false }: { short?: boolean }) {
  const shown = use((s) => s.shown)
  const combine = use((s) => s.combine)
  return (
    <div className="lineup" data-combine={combine || undefined}>
      <div className="figures" role="group" aria-label="Body systems">
        {SYSTEMS.map((s, i) => (
          <button key={s.key} className="figure" aria-pressed={shown.includes(s.key)} aria-keyshortcuts={`${i + 1}`} onClick={(e) => showSystem(s.key, combine || e.shiftKey || e.metaKey || e.ctrlKey)}>
            <img src={fixed(`figures/${s.key}.webp`)[0]} alt="" width="66" height="180" draggable={false} />
            <span>{(short && s.short) || s.name}</span>
          </button>
        ))}
      </div>
      <button className="combine" aria-pressed={combine} onClick={() => set({ combine: !combine })}>{combine ? 'Combining' : 'Combine'}</button>
    </div>
  )
}

export function Depth() {
  const d = theDirector()
  const layers = d?.stage.atlas.layers ?? 6
  const at = use((s) => depthOf(layers, s))
  if (at === null || !d) return null
  const max = layers + 2
  const name = ['Skin', 'Fascia', 'All muscles', '1 layer off'][at] ?? (at === max ? 'Bones' : `${at - 2} layers off`)
  return (
    <div className="depth">
      <span className="depth-end">Skin</span>
      <div className="depth-rail">
        <Range label="Depth" vertical value={max - at} min={0} max={max} onChange={(v) => setDepth(max - v, layers)} text={name} tag={at === 0 || at === max ? '' : name} />
      </div>
      <span className="depth-end">Bones</span>
    </div>
  )
}
