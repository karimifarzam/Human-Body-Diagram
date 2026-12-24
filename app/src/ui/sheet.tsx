// On a phone, details live in a sheet that rests low over the tabs and can be pulled up.
import { Drawer } from '@base-ui/react/drawer'
import { useEffect, useState, type ReactNode } from 'react'

export function Sheet({ open, peek, label, children, id }: { open: boolean; peek: number; label: string; children: ReactNode; id: string }) {
  const low = `${peek}px`
  const [snap, setSnap] = useState<string | number | null>(low)
  useEffect(() => setSnap(low), [id, low])
  return (
    <Drawer.Root open={open} modal={false} disablePointerDismissal snapPoints={[low, 0.94]} snapPoint={snap} onSnapPointChange={(p) => setSnap(p ?? low)}>
      <Drawer.Portal container={typeof document === 'undefined' ? undefined : document.getElementById('sheets')}>
        <Drawer.Viewport className="sheet-view">
          <Drawer.Popup className="sheet" aria-label={label} initialFocus={false} finalFocus={false} data-low={snap === low || undefined}>
            <div className="sheet-grip" onClick={() => setSnap(snap === low ? 0.94 : low)} />
            <Drawer.Content className="sheet-body">{children}</Drawer.Content>
          </Drawer.Popup>
        </Drawer.Viewport>
      </Drawer.Portal>
    </Drawer.Root>
  )
}
