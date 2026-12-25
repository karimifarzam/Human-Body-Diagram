// How to get a report onto the body: what to tell an assistant, what stays private, and an example.
import { Dialog } from '@base-ui/react/dialog'
import { useEffect, useState } from 'react'
import { set, use } from '../store.ts'
import { CloseIcon } from '../ui/icons.tsx'
import { EXAMPLE } from './example.ts'
import { plain } from './format.ts'
import { openReport } from './open.ts'

/** File of the command-line tool, see tool/pack.ts */
declare const TOOL: string

const here = (file: string) => new URL(file, location.origin + location.pathname).href

function Copy({ text, name }: { text: string; name: string }) {
  const [done, setDone] = useState(false)
  useEffect(() => {
    if (!done) return
    const t = setTimeout(() => setDone(false), 2200)
    return () => clearTimeout(t)
  }, [done])
  return (
    <div className="copy">
      <p>{text}</p>
      <button className="solid-button" onClick={() => void navigator.clipboard?.writeText(text).then(() => setDone(true), () => {})}><span aria-live="polite">{done ? 'Copied' : name}</span></button>
    </div>
  )
}

export default function Ask() {
  const open = use((s) => s.asking)
  const close = () => set({ asking: false })
  return (
    <Dialog.Root open={open} onOpenChange={(o) => set({ asking: o })}>
      <Dialog.Portal>
        <Dialog.Backdrop className="veil" />
        <Dialog.Popup className="sheetlike ask">
          <header className="heading"><Dialog.Title render={<h1 />}>See a medical report on the body</Dialog.Title><Dialog.Close className="icon-button" aria-label="Close"><CloseIcon /></Dialog.Close></header>
          <p>Give your report to the assistant you use, such as Claude, ChatGPT or Gemini, together with this request. It reads the report and answers with a link that opens here, with everything the report names marked on the body.</p>
          <Copy name="Copy the request" text={`Show me my medical report on a 3D body. Read ${here('agents.md')} first: it explains how to turn the report into a link.`} />
          <p>In Claude Code, Codex or Antigravity, install the tool once. After that it is enough to say “show my report on the body”.</p>
          <Copy name="Copy the command" text={`npx -y ${here(TOOL)} install`} />
          <p>Any other agent can connect to the tool as well, such as LM Studio, Cursor or a model that runs on your own computer. This puts the tool on the computer and says what to enter in your program.</p>
          <Copy name="Copy the command" text={`npx -y ${here(TOOL)} connect`} />
          <p className="quiet">What the link shows is written in the link itself, behind the # sign, a part that browsers never send. This site receives nothing. Your assistant does read the report, and so can anyone you give the link to, so leave out names and dates of birth.</p>
          <button className="text-button" onClick={() => {
            close()
            void openReport(plain(EXAMPLE))
          }}>Show me an example</button>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
