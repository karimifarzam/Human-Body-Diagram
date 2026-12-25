// On a phone, details live in a sheet that rests low over the tabs and can be pulled up.
import { Drawer } from '@base-ui/react/drawer'
import { useEffect, useState, type ReactNode } from 'react'

export default function Sheet({ open, peek, label, children, id }: { open: boolean; peek: number; label: string; children: ReactNode; id: string }) {
  const low = `${peek}px`
  const stops = [low, 0.55, 0.94]
  // A quick flick down asks to close the sheet; it goes to its lowest stop instead
  const settle = (to: string | number | null, change: { cancel(): void }) => {
    if (to === null) change.cancel()
    setSnap(to ?? low)
  }
  const [snap, setSnap] = useState<string | number | null>(low)
  useEffect(() => setSnap(low), [id, low])
  return (
    <Drawer.Root open={open} modal={false} disablePointerDismissal snapPoints={stops} snapPoint={snap} onSnapPointChange={settle}>
      <Drawer.Portal container={typeof document === 'undefined' ? undefined : document.getElementById('sheets')}>
        <Drawer.Viewport className="sheet-view">
          <Drawer.Popup className="sheet" aria-label={label} initialFocus={false} finalFocus={false} data-low={snap === low || undefined}>
            <div className="sheet-grip" onClick={() => setSnap(stops[(stops.indexOf(snap ?? low) + 1) % stops.length])} />
            <Drawer.Content className="sheet-body">{children}</Drawer.Content>
          </Drawer.Popup>
        </Drawer.Viewport>
      </Drawer.Portal>
    </Drawer.Root>
  )
}
