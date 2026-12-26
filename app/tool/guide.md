{{link}}
# How to show a medical report on a 3D body

For AI assistants. {SITE} is a 3D human body in the browser. With a link that you write, it opens with what matters in a report marked: what will be removed, what is affected, what lies close by. The person can turn the body, compare before and after, tap each finding for an explanation, and see which areas drain through lymph nodes that are taken out.

If you can run commands and have Node 18 or newer, use the tool instead of writing the link yourself. It checks every name and packs the link. This prints its own guide:

    npx -y {TGZ} guide

If your program connects to tools over the Model Context Protocol, or runs a model of its own, this prints what to enter there:

    npx -y {TGZ} connect

Otherwise read on: the link is plain text that you can write by hand.
{{/link}}
{{tool}}
# Show a medical report on a 3D body

{{print}}
In what follows, `human-body` stands for this command:

    {TOOL}

{{/print}}
`human-body` turns a report, a diagnosis or a planned operation into a link. The link opens a 3D body in the browser with what matters in the report marked: what will be removed, what is affected, what lies close by. The person can turn the body, compare before and after, tap each finding for an explanation, and see which areas drain through lymph nodes that are taken out.
{{/tool}}
{{agent}}
# Show a medical report on a 3D body

`show_report` turns a report, a diagnosis or a planned operation into a link. The link opens a 3D body in the browser with what matters in the report marked: what will be removed, what is affected, what lies close by. The person can turn the body, compare before and after, tap each finding for an explanation, and see which areas drain through lymph nodes that are taken out.
{{/agent}}

## Steps

1. Read the report. List the structures it speaks of, with their side. Note whether it is about a woman or a man: there is a body for each.
2. Decide what becomes of each, in one of five states:
   - `removed`: the report says that it is, or will be, taken out.
   - `repaired`: mended, replaced, fused, stented, bypassed, cut open to free what runs through it, or joined to something new.
   - `affected`: where the problem is, such as a tumour, fracture, tear, stone, clot, narrowing or infection. Also what was found by chance or is only being watched; say so in its note.
   - `risk`: stays, but lies close to the operation or is threatened by the problem, or was only freed or moved aside. The body calls this "Close by".
   - `landmark`: stays, and answers what is left or helps to find the way. Its heading is "Stays" before an operation, "Still there" after it, and "For orientation" if there is none.
{{tool}}
3. Check every name that is not plain anatomy: `human-body find "level II axillary nodes" "gallbladder"`. To learn what runs close to a structure on this body: `human-body info "left axillary level II nodes"`, with `--body female` for a woman.
4. Make the link with `human-body show`. If it says that a name is unknown or a side is missing, correct that. Do not guess. Its answer lists what the person will see: check that against the report, sides above all.
5. Give the person the link, bare and on a line of its own, exactly as it came. If you work on their own computer, add `--open` and it opens in their browser as well.
6. Say in a few sentences, in their language, what they will see (below). If the answer lists what drains through the nodes, say which part of the body that is, without saying how likely a swelling is. Then what you assumed and what you added, if anything.
{{/tool}}
{{agent}}
3. Check every name that is not plain anatomy with `find_names`. To learn what runs close to a structure on this body, use `describe_structure`, with `body` set to `female` for a woman.
4. Make the link with `show_report`. If it says that a name is unknown or a side is missing, correct that. Do not guess. Its answer lists what the person will see: check that against the report, sides above all.
5. Give the person the link, bare and on a line of its own, exactly as it came. If `open` can be set and you work on their own computer, set it to `true` and the link opens in their browser as well.
6. Say in a few sentences, in their language, what they will see (below). If the answer lists what drains through the nodes, say which part of the body that is, without saying how likely a swelling is. Then what you assumed and what you added, if anything.
{{/agent}}
{{link}}
3. Write the link as described below.
4. Give the person the link.
5. Say in a few sentences, in their language, what they will see (below). Then what you assumed and what you added, if anything.
{{/link}}

## What they will see

The page opens close to the findings, with the rest of the body as clear as glass and the list of findings beside it. What is removed is pink, what is repaired teal, what is affected orange, and what lies close by violet; what stays has its natural colour. If something is removed, there are two views to switch between. For an operation ahead they are called "Now", which comes first, and "Afterwards". For one that is over they are "Before", which comes first, and "Now". In the second view what was removed is only a faint trace, and what drained through removed lymph nodes turns orange.

## Lumps, and parts of an organ

- A lump that is cut out while the organ stays: `removed` on the organ, with the `size` of the lump. Only the ball goes. If the report gives no size, name the place instead, such as `upper pole of kidney`.
- A lump inside something that is taken out as a whole: `affected` with its size, and the organ, lobe or group of nodes as `removed`.
- A disease that runs through an organ which is taken out, such as adenomyosis in a uterus: in the note of that organ, not as an item of its own.
- `removed` with a `place` and no size takes out that part and leaves the rest.
- With no place, a ball sits in the middle of the structure. Give the place if the report does. If not, tell the person that the exact spot is not known.
- On a breast, clock positions work as reports write them, with the distance from the nipple if it is there: `breast, right, 10 o'clock 5 cm from the nipple, 2.4 cm`. Do not turn them into inner and outer yourself: they mean opposite sides on the left and on the right breast. Any other distance belongs in the note.
- Name a whole structure in one state only. If it fits two, the first in the list above counts.

## Rules

- Mark as `removed`, `repaired` or `affected` only what the report says. If it leaves something open, such as "axillary dissection" without levels, show what is usual and tell the person that you assumed it, so that they can check it with their surgeon.
- What you add from your own knowledge is `risk` or `landmark`, and you tell the person which items those are.
- Take left and right from the report. Left is always the person's own left. If a structure that exists twice has no side, ask.
- Set `body` to `female` or `male` if the report or the person tells which. Do not guess it from a name. Without it, the body follows from organs that only one of them has, and else the page shows the one that was used last.
- What the report calls normal is not marked. If it matters to them, say so in the note on the whole.
- Leave out names, all dates, record numbers, doctors and hospitals, and laboratory values that have no place on a body.
- The page sends nothing anywhere: what stands behind the `#` stays in the browser. But the link holds everything you write in it, and whoever has it can read that. Tell the person so. Do not shorten it with a link service.
- Title, notes and labels in the person's language and in plain words. The structures themselves in English or Latin, so that the body knows them. The buttons of the page are in English.
- Show what matters: seldom more than twelve items.
- No outlook, no odds and no advice about treatment. This is a typical body, not a picture of theirs, and their doctor answers what applies to them: say that once. Signs that need help at once, which any leaflet on the condition names, may be mentioned as such.

{{tool}}
## The case

Items one by one, each as `<name>[, side][, place][, size][: note]`, with `<label> = ` in front if the finding has a name of its own:

    human-body show --title "Left half of the thyroid gland" --when planned --body female \
      --note "A lump in the left lobe. Cells look suspicious." \
      --affected "Lump = left lobe of thyroid gland, 2.3 cm" \
      --removed "left lobe of thyroid gland" --removed "isthmus of thyroid gland" \
      --risk "left recurrent laryngeal nerve: Moves the vocal cord." --risk "parathyroid glands, left"

Or as JSON, from a file or on standard input. This is better for long notes and for anything with quotes in it:

    human-body show - <<'CASE'
    {
      "title": "Slipped disc in the lower back",
      "when": "now",
      "body": "male",
      "note": "The disc between L5 and S1 bulges to the left and presses on a nerve root.",
      "items": [
        { "part": "L5/S1 disc", "side": "left", "at": "back", "state": "affected", "label": "Bulge", "note": "7 mm, towards the canal." },
        { "part": "S1 nerve root", "side": "left", "state": "affected", "note": "Pressed on by the disc." },
        { "part": "Sciatic nerve", "side": "left", "state": "landmark", "note": "Carries the pain down the leg." }
      ]
    }
    CASE

`human-body read '<link>'` turns a link back into JSON, to change something later.
{{/tool}}
{{agent}}
## The case

What `show_report` takes, for example:

    {
      "title": "Left half of the thyroid gland",
      "when": "planned",
      "body": "female",
      "note": "A lump in the left lobe. Cells look suspicious.",
      "items": [
        { "part": "Left lobe of thyroid gland", "state": "affected", "size": "2.3 cm", "label": "Lump" },
        { "part": "Left lobe of thyroid gland", "state": "removed" },
        { "part": "Isthmus of thyroid gland", "state": "removed" },
        { "part": "Recurrent laryngeal nerve", "side": "left", "state": "risk", "note": "Moves the vocal cord." }
      ]
    }

In what follows, a line such as `breast, left, upper outer, 18 mm` is short for `part`, `side`, `at` and `size`.

`read_link` turns a link back into this form, to change something later.
{{/agent}}
{{link}}
## The link

    {SITE}#case?title=…&when=…&body=…&note=…&removed=…&affected=…&risk=…&landmark=…

Everything behind `#case?` is written as in any web address: a space becomes `+` or `%20`, `&` becomes `%26`, `#` becomes `%23`, `%` becomes `%25`, `+` becomes `%2B`. Repeat a state for every structure. Each is `<name>[, side][, place][, size][: note]`, with `<label>=` in front if the finding has a name of its own. For example:

    {SITE}#case?title=Left+half+of+the+thyroid+gland&when=planned&body=female&note=A+lump+in+the+left+lobe.&affected=Lump=left+lobe+of+thyroid+gland,+2.3+cm&removed=left+lobe+of+thyroid+gland&removed=isthmus+of+thyroid+gland&risk=left+recurrent+laryngeal+nerve:+Moves+the+vocal+cord.&risk=parathyroid+glands,+left

Give the whole link in one piece, as a link that can be clicked. The part behind the `#` stays in the browser and is not sent to the site.
{{/link}}

| Field | What it holds |
| --- | --- |
| `title` | What this is about, in a few words |
| `when` | `planned` for an operation ahead, `done` for one that is over, `now` for none. Without it, anything removed or repaired counts as planned. If there are two operations, take the one that the person asks about and put the other in the note. |
| `body` | `female` or `male` |
| `note` | One to three sentences on the whole, such as why the operation is planned |
| `side` | `left`, `right` or `both`. It may also stand in front of the name: `left kidney`. |
| `place`{{tool}} (in JSON: `at`){{/tool}}{{agent}} (called `at`){{/agent}} | Where on the structure: `upper`, `lower`, `front`, `back`, `inner`, `outer`, `middle`, or a few together such as `upper outer`; `proximal`, `distal`; `origin` or `insertion` of a muscle; or a named part, such as `posterior horn` of a meniscus |
| `size` | How big a finding is, with its unit, such as `14 mm`. It is drawn as a ball of that size, so use it for a tumour, nodule, cyst, stone or aneurysm, not for a whole organ. |
| `label` | What the finding is called: `Fracture`, `Tumour`, `Tear` |
| `note` of an item | One plain sentence about it. Everything after the first colon belongs to it, commas and all. |

## Names that work

Everyday, English and Latin names all work: `shin bone`, `tibia`, `ACL`, `gallbladder`, `L4/L5 disc`, `C6 nerve root`, `LAD`, `right kidney`. Say which region the level of a lymph node belongs to, since the neck and the armpit both count theirs from I: `neck level III nodes`, not `level III nodes`. Pieces and places that reports often mean:

{NAMES}

{{link}}
All names, one file for each kind: {LISTS}. A name that the body does not know is not drawn, and the page says so.
{{/link}}
{{tool}}
`human-body list` shows all names by kind, for example `human-body list lymph`.
{{/tool}}
{{agent}}
`list_names` shows all names of one kind, such as `lymph`.
{{/agent}}

## What common operations take out

The report decides. Use this only to translate the name of an operation into structures, and to see what usually lies close by.

| Operation | Removed or repaired | Often close by |
| --- | --- | --- |
| Lump taken out of a breast | removed: `breast` with the size and the place, such as `breast, left, upper outer, 18 mm` or `breast, left, 2 o'clock, 18 mm` | |
| Breast removal (mastectomy) | removed: `breast`; in a man, whose breast is only a region of the skin here, affected: `breast` | `pectoralis major` |
| Axillary lymph node dissection | removed: `axillary level I nodes`, `axillary level II nodes`; `axillary level III nodes` only if the report says so | `long thoracic nerve`, `thoracodorsal nerve`, `intercostobrachial nerve`, `axillary vein` |
| Neck dissection | removed: the levels named, such as `neck level II nodes`; central means `neck level VI nodes` | `accessory nerve`, `internal jugular vein`, `vagus nerve` |
| Thyroid lobectomy, or total thyroidectomy | removed: `left lobe of thyroid gland` or the right one, with `isthmus of thyroid gland`; or `thyroid gland` | `recurrent laryngeal nerve`, `superior laryngeal nerve`, `parathyroid glands` |
| Parotidectomy | removed: `parotid gland` | `facial nerve` |
| Lung lobectomy | removed: the lobe, such as `superior lobe of right lung` | `phrenic nerve` |
| Right hemicolectomy | removed: `caecum`, `appendix`, `ascending colon`, `ileocolic nodes`; joined: `ileum` and `transverse colon` | `ureter`, `duodenum` |
| Sigmoid or rectal resection | removed: `sigmoid colon`, `rectum` as the report says | `ureter`, `urinary bladder` |
| Gallbladder removal | removed: `gallbladder` | `bile duct` |
| Whipple operation | removed: `head of pancreas`, `duodenum`, `gallbladder`, `bile duct`, sometimes `pyloric part of stomach` | `superior mesenteric vein`, `superior mesenteric artery`, `hepatic portal vein` |
| Kidney removal, whole or part | removed: `kidney`; for a part, the lump with its size, or a part such as `upper pole of kidney` | `suprarenal gland`, `renal artery`, `renal vein` |
| Hysterectomy | removed: `uterus`, or only `body of uterus` and `fundus of uterus` if the neck of the womb stays; `uterine tube` and `ovary` only if the report says so | `ureter`, `urinary bladder`, `uterine artery` |
| Radical hysterectomy | removed: `uterus`, `parametrium`, `uterine tube`; the nodes named, such as `obturator nodes`, `external iliac nodes`, `internal iliac nodes` | `ureter`, `urinary bladder`, `obturator nerve` |
| Ovary, tube or both removed | removed: `ovary`, `uterine tube`, or `adnexa` for both | `ureter`, `suspensory ligament of ovary` |
| Fibroid or ovarian cyst taken out | removed: `body of uterus` or `ovary`, with the size and the place | |
| Cone taken out of the cervix | removed: `cervix of uterus, lower`, or its size | |
| Caesarean | repaired: `isthmus of uterus` | `urinary bladder` |
| Testicle removal | removed: `testis`, `epididymis` | |
| Radical prostatectomy | removed: `prostate`, `seminal vesicles`; perhaps `obturator nodes`, `external iliac nodes` | `cavernous nerves of penis`, `urethra`, `rectum` |
| Hip replacement | removed: `femoral head`, `femoral neck`; repaired: `acetabulum` | `sciatic nerve` |
| Knee replacement | repaired: `distal femur`, `tibial plateau`; removed: `medial meniscus`, `lateral meniscus`, `anterior cruciate ligament` | `common fibular nerve`, `popliteal artery` |
| ACL reconstruction | repaired: `anterior cruciate ligament`; affected: where the graft comes from, such as `patellar tendon` or `semitendinosus tendon` | `infrapatellar branch of saphenous nerve` |
| Rotator cuff repair | repaired: the tendon named, such as `supraspinatus tendon` | `axillary nerve` |
| Disc operation | affected: the disc, such as `L5/S1 disc`, and the nerve root that it presses on, such as `S1 nerve root`; how big the bulge is and what is taken out go in the note | |
| Spinal fusion | removed: the disc; repaired: the vertebrae, such as `L4` and `L5` | the nerve roots |
| Carpal tunnel release | repaired: `flexor retinaculum of wrist`; affected: `median nerve` | |
| Coronary bypass | affected: the narrowed artery, such as `LAD`; grafts as landmarks: `internal thoracic artery`, `great saphenous vein` | |
| Carotid operation | repaired: `internal carotid artery` | `hypoglossal nerve`, `vagus nerve` |
| Inguinal hernia repair | repaired: `inguinal region` | `ilioinguinal nerve`; in a man `ductus deferens`, in a woman `round ligament of uterus` |

A sentinel node differs from person to person and is not marked on this body. For the breast it is usually one of the `axillary level I nodes`: show these as a landmark and say so, or say it in the note if they are removed themselves.

Not in this body: vocal cords, cystic duct, single facet joints (use the upper vertebra of the two with `lower back`, an item for each side), the inner ear, most of the peritoneum, a pregnancy, and anything that is put in, such as stents, plates and mesh. Where something was taken out, the skin above it keeps its shape.
