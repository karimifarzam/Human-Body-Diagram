// Latin names and descriptions, loaded after the body is on screen.
import { loadTexts } from './body/stage.ts'
import { set } from './store.ts'

export const texts = new Map<string, { l?: string; t?: string; u?: string }>()

export async function bringTexts() {
  for (const [k, v] of Object.entries(await loadTexts())) texts.set(k, v)
  set({ texts: true })
}
