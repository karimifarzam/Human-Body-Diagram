// The line-up: ten small bodies, one per system. Tapping one shows it on the stage.
import { fixed } from '../body/files.ts'
import { WRAPS } from '../body/looks.ts'
import { SYSTEMS, systemInfo } from '../body/systems.ts'
import { setDepth, showSystem, depthOf } from '../actions.ts'
import { set, use } from '../store.ts'
import { useAtlas } from './atlas.ts'
import { Range } from './bits.tsx'

export function Lineup({ short = false }: { short?: boolean }) {
  const shown = use((s) => s.shown)
  const combine = use((s) => s.combine)
  const body = use((s) => s.body)
  return (
    <div className="lineup" data-combine={combine || undefined}>
      <div className="figures" role="group" aria-label="Body systems">
        {SYSTEMS.map((s, i) => (
          <button key={s.key} className="figure" aria-pressed={shown.includes(s.key)} aria-keyshortcuts={i < 9 ? `${i + 1}` : undefined} onClick={(e) => showSystem(s.key, combine || e.shiftKey || e.metaKey || e.ctrlKey)}>
            <img src={fixed(`figures/${body === 'female' ? 'female-' : ''}${s.key}.webp`)[0]} alt="" width="66" height="180" draggable={false} />
            <span>{(short && s.short) || s.name}</span>
          </button>
        ))}
      </div>
      <button className="combine" aria-pressed={combine} onClick={() => set({ combine: !combine })}>{combine ? 'Combining' : 'Combine'}</button>
    </div>
  )
}

export function Depth() {
  const atlas = useAtlas()
  const layers = atlas?.layers ?? 6
  const at = use((s) => depthOf(layers, s))
  if (at === null || !atlas) return null
  const first = WRAPS.length, max = layers + first
  const name = at < first ? systemInfo(WRAPS[at]).name : at === max ? 'Bones' : ['All muscles', '1 layer off'][at - first] ?? `${at - first} layers off`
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
