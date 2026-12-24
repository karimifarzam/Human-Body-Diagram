// The app's side of the start page: takes over the files that were asked for before this code arrived,
// and tells the loading bar how the rest is coming along. See early.ts.
import type { Early } from './early.ts'

export const early = (window as unknown as { __early: Early }).__early
