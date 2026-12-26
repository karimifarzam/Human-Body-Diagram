// What reports name and neither body has, and what to show instead.
const HINTS: [RegExp, string][] = [
  [/sentinel/i, 'Which node is the sentinel node differs from person to person, so none is marked as such. For the breast it is usually one of the axillary level I nodes: show that group as a landmark and say so.'],
  [/lateral (neck|cervical) (lymph )?(node|compartment|dissection)/i, 'The nodes at the side of the neck are its levels II to V. Name those that the report gives, such as "neck level III nodes".'],
  [/vocal (cord|fold)|glottis/i, 'The vocal cords are not part of this body. Use "Voice box", or "Recurrent laryngeal nerve" for the nerve that moves them.'],
  [/cystic duct/i, 'The cystic duct is not part of this body. Use "Gallbladder" and "Bile duct".'],
  [/facet|zygapoph/i, 'Facet joints are not named one by one. Use the upper vertebra of the two with "at": "lower back", such as L4 for the joints between L4 and L5, and an item for each side that is affected.'],
  [/conus|filum/i, 'The end of the spinal cord has no name of its own. Use "Spinal cord" with "at": "lower", or "Cauda equina" for the roots below it.'],
  [/(vertebral|spinal|central) canal|lateral recess|foram(en|ina)|spinal stenosis/i, 'Spaces are not named. Use what is in the way or what is pressed on: the disc, the vertebra, or a nerve root such as "L5 nerve root".'],
  [/inner ear|cochlea|ear ?drum|tympanic membrane|ossicle/i, 'The inner ear and the eardrum are not part of this body.'],
  [/placenta|f(o)?etus|embryo|pregnan|amnio|umbilical cord/i, 'The female body is not pregnant. Use "Uterus", "Cervix of uterus" or "Uterine tube", and say the rest in the note.'],
  [/pouch of douglas|cul.de.sac|rectouterine/i, 'Spaces are not named. Use what borders on it, such as "Uterus" or "Uterosacral ligament".'],
  [/hymen|introitus/i, 'Use "Vagina" or "Vulva".'],
  [/mesentery|peritoneum|mesorectum/i, 'The peritoneum is there only in part. Use the bowel that it holds, or "Greater omentum", "Lesser omentum" or "Mesocolon".'],
  [/inguinal canal|hernia sac/i, 'Use "Inguinal region" for the place, and "Ilioinguinal nerve" for what runs there, with "Ductus deferens" in a man or "Round ligament of uterus" in a woman.'],
  [/\b(stent|screw|plate|mesh|port|drain|catheter|prosthes|implant|pacemaker|flap)/i, 'Things that are put in are not drawn. Mark the structure that they are put into as "repaired" and name them in its note.'],
  [/\b(scar|incision|wound|margin)s?\b/i, 'Use the region of the skin, such as "Inguinal region" or "Hypochondriac region".'],
  [/(ectomy|otomy|ostomy|plasty|scopy|desis|rrhaphy)\b|\b(dissection|clearance|resection|excision|biopsy|replacement|fusion|reconstruction|bypass|repair)\b/i, 'That is an operation. Name the structures that it removes or repairs; "guide" has a table of common operations.'],
]

/** The word for a finding in a name, if there is one, as a label */
export function findingIn(name: string): string | undefined {
  const w = /\b(?!zyg|str|st)[a-z]*(?:oma|omas|omata|itis|osis|oses|iasis|malacia|pathy)\b|\b(?:tumou?r|cancer|mass|lesion|nodule|lump|cyst|polyp|stone|calculus|calculi|abscess|aneurysm|fracture|tear|rupture|metasta\w+|infarct\w*|clot|embol\w+|bleed\w*|h(?:a)?emorrhage|prolapse|protrusion|bulge|extrusion|sequester|stenosis|spur|ulcer|fistula|(?:o)?edema|effusion|swelling)s?\b/i.exec(name)?.[0]
  return w && w[0].toUpperCase() + w.slice(1).toLowerCase()
}

export const hintFor = (name: string) => HINTS.find(([re]) => re.test(name))?.[1]
