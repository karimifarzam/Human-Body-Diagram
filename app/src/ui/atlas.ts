// The body on show, for everything that reads from its atlas. It is another one once the person has switched.
import { theDirector } from '../actions.ts'
import type { Atlas, Entity } from '../body/atlas.ts'
import { use, type State } from '../store.ts'

/** Nothing until the model is there */
export function useAtlas(): Atlas | null {
  use((s) => s.body)
  return theDirector()?.stage.atlas ?? null
}

/** A structure that the store holds by its number */
export function useEntity(pick: (s: State) => number | null): Entity | null {
  const atlas = useAtlas(), i = use(pick)
  return i === null ? null : atlas?.entities[i] ?? null
}
