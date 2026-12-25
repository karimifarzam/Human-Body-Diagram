// A report to try the view with. Made up, and typical.
import type { Case } from './format.ts'

export const EXAMPLE: Case = {
  title: 'Lymph nodes of the left armpit',
  when: 'planned',
  body: 'female',
  note: 'An example. A node beside a breast tumour held cancer cells, so the nodes of levels I and II are to be taken out. Those of level III stay.',
  items: [
    { part: 'Axillary level I nodes', side: 'left', state: 'removed', note: 'Below the smaller chest muscle. Most of the lymph of the breast and arm comes here first.' },
    { part: 'Axillary level II nodes', side: 'left', state: 'removed', note: 'Behind and in front of the smaller chest muscle.' },
    { part: 'Breast', side: 'left', at: 'upper outer quadrant', state: 'affected', size: 1.8, label: 'Tumour' },
    { part: 'Long thoracic nerve', side: 'left', state: 'risk', note: 'Holds the shoulder blade against the ribs.' },
    { part: 'Thoracodorsal nerve', side: 'left', state: 'risk', note: 'Drives the broad muscle of the back.' },
    { part: 'Intercostobrachial nerve', side: 'left', state: 'risk', note: 'Feels the skin of the inner arm, which is often numb after this operation.' },
    { part: 'Axillary vein', side: 'left', state: 'risk', note: 'The upper edge of the operation.' },
    { part: 'Axillary level III nodes', side: 'left', state: 'landmark', note: 'These stay.' },
    { part: 'Pectoralis minor', side: 'left', state: 'landmark', note: 'Divides the armpit into its three levels.' },
  ],
}
