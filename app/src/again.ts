// What to do when something does not arrive. Phones lose their connection for a moment all the time, and a page
// that has been open since before an update may ask for files that are no longer there.

export const pause = (ms: number) => new Promise<void>((r) => setTimeout(r, ms))

/** The file is not there. Asking again will not bring it. */
export class Missing extends Error {}
/** Errors lose their kind on the way out of a worker */
const MARK = 'is not there'
export const missing = (url: string) => new Missing(`${url} ${MARK}`)
export const isMissing = (e: unknown) => e instanceof Missing || String(e).includes(MARK)

/** Do something that may fail for a moment, a few times over, with longer and longer waits */
export async function patiently<T>(job: (round: number) => Promise<T>, rounds = 4, first = 500): Promise<T> {
  for (let k = 0; ; k++) {
    try {
      return await job(k)
    } catch (e) {
      if (k + 1 >= rounds || isMissing(e)) throw e
      await pause(first * 2 ** k)
    }
  }
}

const NOTE = 'human-body-renewed'
/** Get the page anew, with the address of what is on show. Not twice in a row: false if that has not helped. */
export function renew(): boolean {
  try {
    if (Date.now() - Number(sessionStorage.getItem(NOTE) ?? 0) < 120_000) return false
    sessionStorage.setItem(NOTE, String(Date.now()))
  } catch {
    return false
  }
  location.reload()
  return true
}

/** Code that is only brought in when it is wanted. It keeps trying, so what waits for it never breaks down. */
export async function bring<T>(load: () => Promise<T>): Promise<T> {
  for (let k = 0; ; k++) {
    try {
      return await load()
    } catch {
      // Some browsers remember that it failed, and an old page asks for what an update has taken away
      if (k === 2 && navigator.onLine) renew()
      await pause(Math.min(8000, 500 * 2 ** k))
    }
  }
}
