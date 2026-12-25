// The few settings there are, and where the model comes from.
import { Dialog } from '@base-ui/react/dialog'
import { Popover } from '@base-ui/react/popover'
import { Switch } from '@base-ui/react/switch'
import { useState } from 'react'
import { theDirector } from '../actions.ts'
import { HOME } from '../home.ts'
import { set, use, type State, type Theme } from '../store.ts'
import { Choice } from './bits.tsx'
import { CloseIcon, SettingsIcon } from './icons.tsx'

function Toggle({ name, on, change }: { name: string; on: boolean; change(v: boolean): void }) {
  return (
    <label className="setting">
      <span>{name}</span>
      <Switch.Root className="switch" checked={on} onCheckedChange={change}><Switch.Thumb className="switch-thumb" /></Switch.Root>
    </label>
  )
}

/** `open`: from the start, for a person who has pressed the button already */
export default function Settings({ open }: { open: boolean }) {
  const theme = use((s) => s.theme)
  const labels = use((s) => s.labels)
  const deep = use((s) => s.deep)
  const quality = use((s) => s.quality)
  const [about, setAbout] = useState(false)
  const gpu = theDirector()?.stage.gpu
  return (
    <>
      <Popover.Root defaultOpen={open}>
        <Popover.Trigger className="icon-button" aria-label="Settings"><SettingsIcon /></Popover.Trigger>
        <Popover.Portal>
          <Popover.Positioner side="bottom" align="end" sideOffset={10} collisionPadding={12}>
            <Popover.Popup className="popup" aria-label="Settings">
              <div className="setting"><span>Background</span><Choice<Theme> small label="Background" value={theme} onChange={(v) => set({ theme: v })} options={[{ value: 'dark', name: 'Black' }, { value: 'light', name: 'White' }]} /></div>
              <div className="setting"><span>Detail</span><Choice<State['quality']> small label="Detail" value={quality} onChange={(v) => set({ quality: v })} options={[{ value: 'auto', name: 'Auto' }, { value: 'fine', name: 'Finest' }, { value: 'light', name: 'Lighter' }]} /></div>
              <Toggle name="Labels where muscles attach" on={labels} change={(v) => set({ labels: v })} />
              <Toggle name="Bursae, tendon sheaths and deep fascia" on={deep} change={(v) => set({ deep: v })} />
              <Popover.Close className="text-button" onClick={() => set({ asking: true })}>See a medical report on the body</Popover.Close>
              <Popover.Close className="text-button" onClick={() => setAbout(true)}>Sources and licences</Popover.Close>
              {HOME && <a className="text-button" href={HOME.url}>More projects by {HOME.name}</a>}
              {gpu && <p className="quiet">Drawing with {gpu === 'webgpu' ? 'WebGPU' : 'WebGL 2'}</p>}
            </Popover.Popup>
          </Popover.Positioner>
        </Popover.Portal>
      </Popover.Root>
      <Dialog.Root open={about} onOpenChange={setAbout}>
        <Dialog.Portal>
          <Dialog.Backdrop className="veil" />
          <Dialog.Popup className="sheetlike">
            <header className="heading"><Dialog.Title render={<h1 />}>Sources and licences</Dialog.Title><Dialog.Close className="icon-button" aria-label="Close"><CloseIcon /></Dialog.Close></header>
            <Credits />
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>
    </>
  )
}

const Out = ({ to, children }: { to: string; children: React.ReactNode }) => <a href={to} target="_blank" rel="noreferrer">{children}</a>

function Credits() {
  return (
    <div className="credits">
      <p>The body is based on <Out to="https://www.z-anatomy.com">Z-Anatomy</Out> by Gauthier Kervyn and contributors, cleaned, rigged and re-meshed for this app. It is shared under <Out to="https://creativecommons.org/licenses/by-sa/4.0/">CC BY-SA 4.0</Out>, and so is the adapted model here.</p>
      <p>Z-Anatomy itself builds on <Out to="https://lifesciencedb.jp/bp3d/">BodyParts3D</Out>, © The Database Center for Life Science, CC BY 4.0, which also supplies the kidneys used here. The inner ear is left out, because its model may not be used commercially. The brain comes from the <Out to="https://brainder.org">Brainder</Out> and University of Washington models, and the skull openings from Cranial Nerves and Foramina, University of Dundee CAHID, CC BY 4.0.</p>
      <p>The female body is the same model in a second shape. Its pelvis follows that of a scanned woman, from the <Out to="https://humanatlas.io/3d-reference-library">Human Reference Atlas</Out> by Kristen Browne and Heidi Schlehlein, HuBMAP, made from the Visible Human data of the National Library of Medicine, CC BY 4.0. Its skin was shaped after <Out to="https://static.makehumancommunity.org">MakeHuman</Out>, CC0.</p>
      <p>Descriptions marked Wikipedia are shortened from English Wikipedia, CC BY-SA. The rest were written for this app.</p>
      <h2>What is an estimate</h2>
      <p>Joint movement follows published ranges and rhythms. How hard each muscle works is a teaching estimate, set by hand for each movement, not a measurement of a person. How much a muscle shortens is measured on this model. Heart output, pulse and nerve speeds are typical adult values.</p>
      <p>The female body has the average measures of the women in the <Out to="https://www.openlab.psu.edu/ansur2/">ANSUR II</Out> survey who are as tall as she is, and muscles smaller by the shares found when <Out to="https://pubmed.ncbi.nlm.nih.gov/10904038/">468 men and women were scanned</Out>. It is not a scan of one person.</p>
      <h2>What was added by hand</h2>
      <p>These were missing from the source model and were drawn along the course given in anatomy textbooks: the phrenic nerve, the inferior gluteal nerve, the muscular branches of the cervical plexus, half of the cauda equina, the motor pathway through the brain and cord, the nerves of the voice box, the nerve from the ribs to the inner arm, the fine nerves beside the prostate, and the last branch from each nerve into its muscle. Both vagus nerves were led along their textbook course.</p>
      <p>The segments of the liver, the lobes of the thyroid, the parts of the stomach, pancreas and kidney, and the borders between parts of the large bowel were cut along textbook lines. In a person these borders follow the vessels and vary.</p>
      <p>Some flaws of the source model were mended. The thyroid, parathyroid and parotid glands had only an outer face and were given an inner one, the gap between the sigmoid colon and the rectum was closed, and the angular outlines of the limb bones were rounded.</p>
      <p>The womb, the ovaries and tubes, the vagina, the gland and ducts of the breast, and the vessels, nerves and lymph paths of all these were modelled for this app at typical adult sizes.</p>
      <p>The fascia is a sheet made for this app: laid over the muscles and divided into the regions that textbooks name. The fat fills the room that the model leaves between this sheet and the skin, which is that of a lean adult. The deeper pads of fat, the sheet of fibre in the belly’s fat, the cartilage of the ear and the bursa at the elbow were added too.</p>
      <p>The source model had lymph nodes but no lymph vessels. All vessels, trunks and ducts were drawn for this app along their textbook course. The fine net under the skin shows which way lymph runs, not the exact vessels of a person. The nodes were given typical sizes, and 44 of the 468 were moved to the vessel they are named after.</p>
      <p>Which way the blood runs was worked out from the width of the vessels, with some branches set by hand.</p>
      <p>This is a learning tool, not medical advice.</p>
    </div>
  )
}
