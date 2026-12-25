// What reports name and this body does not have, and what to show instead.
const HINTS: [RegExp, string][] = [
  [/sentinel/i, 'Which node is the sentinel node differs from person to person, so none is marked as such. For the breast it is usually one of the axillary level I nodes: show that group as a landmark and say so.'],
  [/vocal (cord|fold)|glottis/i, 'The vocal cords are not part of this body. Use "Voice box", or "Recurrent laryngeal nerve" for the nerve that moves them.'],
  [/cystic duct/i, 'The cystic duct is not part of this body. Use "Gallbladder" and "Bile duct".'],
  [/facet|zygapoph/i, 'Facet joints are not named one by one. Use the vertebra with "at": "back", for example L4.'],
  [/inner ear|cochlea|ear ?drum|tympanic membrane|ossicle/i, 'The inner ear and the eardrum are not part of this body.'],
  [/uter(us|ine)|ovar(y|ies|ian)|fallopian|cervix uteri|vagin|vulva|endometri/i, 'This body is male. It has no such structure yet.'],
  [/mesentery|peritoneum|mesorectum/i, 'The peritoneum is there only in part. Use the bowel that it holds, or "Greater omentum", "Lesser omentum" or "Mesocolon".'],
  [/inguinal canal|hernia sac/i, 'Use "Inguinal region" for the place, and "Ilioinguinal nerve" or "Ductus deferens" for what runs there.'],
  [/\b(stent|screw|plate|mesh|port|drain|catheter|prosthes|implant|pacemaker|flap)/i, 'Things that are put in are not drawn. Mark the structure that they are put into as "repaired" and name them in its note.'],
  [/\b(scar|incision|wound|margin)s?\b/i, 'Use the region of the skin, such as "Right iliac region" or "Inguinal region".'],
  [/(ectomy|otomy|ostomy|plasty|scopy|desis|rrhaphy)\b|\b(dissection|clearance|resection|excision|biopsy|replacement|fusion|reconstruction|bypass|repair)\b/i, 'That is an operation. Name the structures that it removes or repairs; "guide" has a table of common operations.'],
]

export const hintFor = (name: string) => HINTS.find(([re]) => re.test(name))?.[1]
