# Human body

A 3D atlas of the human body, male and female, that runs in the browser, on a computer or a phone. Peel it from skin to bone, search for any muscle or bone, contract a muscle that lies out of sight, turn a joint about its pivot, play a movement and read how hard each muscle works, follow a heartbeat, or trace a command from the brain to a muscle.

![The muscles of the whole body, with the systems to choose from below](docs/open.webp)

## Run it

You need Node 22.18 or newer.

```bash
cd app
npm install
npm run dev
```

`npm run build` writes the finished site to `app/dist`. It is a folder of static files that any web host can serve. Opening `index.html` straight from disk does not work, because browsers do not let such pages load their own data.

The body itself is in `.bin` files. Some hosts, claude.ai artifacts among them, only serve web file types and refuse those. For such hosts, `npm run build:text` writes the same site to `app/dist-text` with the body as JSON. That is about 7% more to download, provided the host compresses what it sends.

To host it inside another site, name the folder it will live in. Setting the two variables as well adds a link back to that site in the settings:

```
VITE_HOME=/projects/ VITE_HOME_NAME="Your name" npm run build -- --base=/projects/human-body/
```

## What it does

**Explore.** Skin, fat, fascia, muscles, skeleton, joints, vessels, nerves, organs and lymph, one at a time or combined. A slider goes from skin to bone, taking the muscles off layer by layer. Tap any structure to select it, or press `/` and type: search knows everyday words (collarbone, six pack, ACL) as well as the English and Latin names.

**Two bodies.** *Male* and *Female* turn one body into the other, and whatever you were looking at stays in view. The female body has its own pelvis, proportions and muscle sizes, breasts with their glands and ducts, uterus, tubes, ovaries, and the vessels and nerves that go with them. Movements, blood, signals and reports work on both.

![Muscles and skeleton of both bodies, the male one on the left](docs/bodies.webp)

**Under the skin.** The fat comes off as a layer of its own, with the veins, nerves and fine lymph vessels that run in it. Deeper pads of fat, such as those of the cheek, the knee and around the kidneys, show between the structures they fill.

![The layer of fat, with the veins of the arms and the fine lymph vessels in it](docs/fat.webp)

**One muscle up close.** It opens from the side that shows most of it. Whatever covers the muscle turns to glass, and the places where it starts and ends are marked on the bone. Drag *Contraction* from 0 to 100% and the body makes the movement the muscle is best known for, while the camera keeps the muscle in sight and the panel says how much shorter it has become.

![Levator scapulae, a muscle under the trapezius, fully contracted](docs/levator.webp)

**One joint up close.** Pick a joint, a ligament or a bone and move it the same way. The pivot and the axis it turns about are drawn on the body, the panel gives the angle and the usual range, and names what pulls. Joints that move in several ways have a slider for each.

![The shoulder joint, turned out to 80 degrees](docs/joint.webp)

**Move.** 59 movements, from a shrug to walking. Each lists the muscles at work, how hard each one works at that moment, and whether it is shortening, lengthening or holding. Pause, drag through the movement, slow it down, or add weight.

![Halfway through a squat](docs/squat.webp)

**Blood.** A beating heart that sends a pulse out through the arteries with every beat. Change the heart rate, drag through one beat, or follow the blood to one place.

![The circulation, held in the middle of a heartbeat](docs/blood.webp)

**Lymph.** The whole network, from the fine vessels under the skin past 468 nodes to the two ducts that empty into the blood at the neck. Pick a vessel and follow the lymph from there, past the nodes on its way.

![The lymphatic system: vessels, nodes, spleen and thymus](docs/lymph.webp)

**Signals.** Pick a muscle and watch the command leave the motor cortex, cross over, run down the cord and out along the nerves, with the distance and the milliseconds for every stretch.

![A command on its way from the brain to the front of the shin](docs/signals.webp)

**Medical reports.** A link can carry what a report says: what will be removed, what is affected, what lies close by. The body it is about then shows it, before and after, together with the areas whose lymph runs through nodes that are taken out. The link holds the report itself, in plain words; nothing is sent to a server. *See a medical report on the body*, in the search and in the settings, has an example and explains how to have an assistant write such a link.

![An example report: lymph nodes of the armpit, with a tumour in the breast](docs/report.webp)

On a phone the panels become a sheet that you drag up from the bottom edge.

![The body, one muscle and a squat on a phone](docs/phone.webp)

Every structure, movement and route has its own address, such as `#levator-scapulae`, `#move-squat` or `#signals-tibialis-anterior`, so a view can be bookmarked or shared.

## The tool for assistants

`human-body` is a command that Claude Code, Codex, Antigravity and other assistants use to turn a report into such a link. It needs Node 18 or newer, checks every name against both bodies, knows what lies within a centimetre of each structure, says what drains through the nodes that go, and works without a network connection. This installs it as a skill for the assistants on a computer:

```bash
npx -y https://farzamkarimi.com/projects/human-body/human-body.tgz install
```

After that, start the assistant anew, give it the report and say "show this on the body". An assistant that cannot run commands, such as one in a chat window, can read [agents.md](https://farzamkarimi.com/projects/human-body/agents.md) and write the link by hand. By hand it works as well:

```bash
npx -y https://farzamkarimi.com/projects/human-body/human-body.tgz show --title "Gallbladder operation" --removed "gallbladder" --risk "bile duct"
```

### Connect any other agent

Agents of all kinds can use the same tool, also those that run a model on your own computer, in which case a report never leaves it. This puts the tool into `~/.human-body` and prints what to enter in each kind of program:

```bash
npx -y https://farzamkarimi.com/projects/human-body/human-body.tgz connect
```

| What the program takes | What it gets |
| --- | --- |
| A command, such as LM Studio, Cursor, Claude Desktop, Gemini CLI or VS Code | `human-body mcp`: the [Model Context Protocol](https://modelcontextprotocol.io) over standard input and output |
| An address, such as Open WebUI or n8n | `human-body serve`: the same at `http://127.0.0.1:7315/mcp`, and as OpenAPI at `/openapi.json` |
| Functions for a model that you run yourself, for example with Ollama, llama.cpp or vLLM | `human-body tools` prints them, `human-body call <name> '<json>'` runs one |

There are six functions: `show_report`, `find_names`, `describe_structure`, `list_names`, `read_link` and `read_guide`. The tool speaks revision 2026-07-28 of the protocol and the four before it. `serve` listens on this computer only and turns away web pages from elsewhere. With `--host` it can be reached from outside, and then asks for a token.

The source is in `app/tool`. `npm run tool` packs it and writes `agents.md` and the lists of names into `app/public`; `npm run build` does that too. The address of the site is in `app/tool/guide.ts` and can be set with `HUMAN_BODY_SITE`.

## How it works

**The engine** is written in Rust with [wgpu](https://github.com/gfx-rs/wgpu) and compiled to WebAssembly. It draws with WebGPU (0.2 MB to download) and falls back to WebGL 2 (about 1 MB) where that is missing.

**The light** follows cinematic rendering of CT scans. While the body moves, six softboxes are worked out in closed form, with one soft shadow and ambient occlusion. As soon as it rests, every frame adds real shadowed light samples, several hundred in the end, so that soft shadows, light caught between muscles and light glowing through thin tissue settle into a finished picture. CT cinematic rendering traces rays through a scanned volume; this reaches a similar look on surfaces that can still be peeled apart and moved.

**The model** has 1,923 named structures. Only the left half and the midline are stored; the right half is drawn as a mirror image. Each system comes in three levels of detail (1.4, 5.6 and 14 MB in total). The skeleton appears first, after 0.16 MB of shapes, the muscles follow with 0.34 MB, and finer shapes arrive while you look around.

**The start** is a small script in the page itself (`app/src/early.ts`). It asks for all that the first picture needs at once and shows how that comes along on a still of the skeleton, which fills from the feet up and then gives way to the real one in the same place. `pipeline/figures.py` draws the still with the same renderer. The browser moves the line and the number by itself, so they do not stop while the renderer starts. The renderer needs seven pipelines for that picture. The other ten are made later, beside the page and in moments when nothing moves, because Safari shows no frame while it makes one (`app/src/body/pipelines.ts`). What the first picture took stays on the device for later visits.

**The female body** is the same model carried into a second shape by two smooth fields, one for what lies inside and one for the skin. The renderer applies them once, when you switch, so she costs no more to draw. The fields take 0.4 MB, and what only she has another 0.05 to 1 MB, depending on the detail. Nothing of it loads before you reach for the switch.

**Movement** runs on 135 joints. The shoulder blade glides on the ribs, and muscles lie on tracks that are held by bones and bend around joints. A muscle that shortens gets thicker, because its volume stays the same.

**Nerve routes** are found on the nerves of the model itself: from the right level of the spinal cord, along the named nerves, to the place where the nerve enters the muscle. Blood and lymph find their way along the vessels in the same manner.

**The interface** is React with [Base UI](https://base-ui.com).

| Folder | What is in it |
| --- | --- |
| `app/` | The site: interface, movements, heart, signals, tests |
| `app/tool/` | The command for assistants, the connection for other agents, and the guide that it and the site give them |
| `crates/engine/` | The renderer, for the browser and for test pictures |
| `crates/bake/` | Turns the source models into small packs, with muscle tracks, joints and baked shade |
| `pipeline/` | Downloads and prepares the source models |
| `pipeline/female/` | Works out the female body from the male one, in ten steps |
| `data/` | What the app says about muscles, nerves, names and structures, and what clinics call them, as plain text |

## Change it

Movements are in `app/src/move/library.ts` and need nothing but `npm run dev`.

After a change in `crates/engine`, compile the engine for the browser. This needs Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen`, and `npm install` in `app`.

```bash
./build.sh webgpu webgl
```

After a change in `data` or `crates/bake`, rebuild the packs. The first command downloads about 280 MB of source models. The second needs Rust and a Python with `bpy`, `numpy`, `scipy` and `trimesh`, which you can name in `$PYTHON`.

```bash
pipeline/fetch.sh ../anatomy
```

```bash
pipeline/run.sh ../anatomy
```

The female body is worked out the first time and kept. To make it again, after a change to the shape of the male body or in `pipeline/female`, delete `raw/woman.json` in the work folder first.

## Check it

`npm test` in `app` checks that joints stay within their range, that every muscle has its ends, nerve and description, that search finds what people type, that blood and lymph take their textbook ways, that all of this holds for both bodies, that the heart keeps to physiology, that the names in reports find what they mean, that everything the guide for assistants teaches is true, and that agents can connect over both ways and all revisions.

`cargo test --release -p bake` checks the steps that cut, close and round parts of the source model.

Another check bends the body through every movement and lists the soft parts that drift from the skeleton, come apart or stretch the most, so you know where to look after a change:

```bash
node app/test/poses.ts > poses.json
```

```bash
cargo run --release -p engine --features native --example strain -- app/public/atlas poses.json
```

A third takes every muscle through the movement that the app shows it in, and lists those that do not get shorter. `WOMAN=1` in front of either check runs it in the female body:

```bash
node app/test/pulls.ts > pulls.json
```

```bash
cargo run --release -p engine --features native --example pull -- app/public/atlas pulls.json
```

Every mode has been walked through in Chromium, with WebGPU and with WebGL, in windows from a 320-pixel phone to a 1920-pixel monitor. That was done on a machine without a graphics card. Frame rates on real phones and computers have not been measured, and Safari and Firefox have not been tried.

## What is measured and what is estimated

- How much a muscle shortens is measured on this model, along the muscle's track, from the start of the movement it is shown in.
- How hard each muscle works is a teaching estimate, set by hand for each movement. It is not a recording of a person.
- Joint ranges and rhythms follow published values. Heart output, pulse and nerve speeds are typical adult values.
- Some structures are missing from the source model and were drawn along their textbook course: the phrenic nerve, the inferior gluteal nerve, the muscular branches of the cervical plexus, half of the cauda equina, the motor pathway through brain and cord, and the last branch from each nerve into its muscle. Brows, lashes and the inner walls of lids and nostrils were added too.
- The nerves of the voice box, the nerve from the ribs to the inner arm and the fine nerves beside the prostate were drawn the same way, and both vagus nerves were led along their textbook course.
- Organs that surgeons divide are cut here along textbook lines: the segments of the liver, the lobes of the thyroid, the parts of the stomach, pancreas and kidney, and where one part of the large bowel ends and the next begins. In a person these borders follow the vessels and vary. Levels of lymph nodes and places on bones follow the usual clinical definitions.
- The female body is not a scan of one person. It is the male model reshaped: the pelvis after that of a scanned woman and published averages, height and girths after the women of the ANSUR II survey who are 1.59 m tall, the form of the skin after MakeHuman, and muscles smaller by the shares found in 468 men and women. Uterus, tubes, ovaries, vagina, breasts and the vessels, nerves and lymph paths of all these were modelled for this app at typical adult sizes.
- The fat fills the room that the model leaves between the skin and the fascia, which is that of a lean adult. Its deeper pads, the sheet of fibre in the belly's fat, the cartilage of the ear and the bursa at the elbow were added too.
- The fascia is a sheet made for this app: laid over the muscles and divided into the regions that textbooks name.
- The source has lymph nodes but no lymph vessels. All vessels, trunks and ducts were drawn along their textbook course. The fine net under the skin shows which way lymph runs, not the exact vessels of a person. The nodes were given typical sizes, and 44 of the 468 were moved to the vessel they are named after.
- Some flaws of the source model were mended. The thyroid, parathyroid and parotid glands had only an outer face and were given an inner one, the gap between the sigmoid colon and the rectum was closed, and the angular outlines of the limb bones were rounded. In about 30 muscles the start and the end, or the areas that mark them on the bones, were the wrong way round or on the wrong side, and were set right after the textbooks. The fibres of the rib, belly and tongue muscles were laid in the direction they really run.
- The inner ear is missing, because its model may not be used commercially.

This is a learning tool, not medical advice.

## Licences and thanks

The code is under the [MIT licence](LICENSE). The body is not: the model in `app/public/atlas`, the names and texts in `data` that go into it, and the pictures in this repository are under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), like the work that they come from.

The body is adapted from [Z-Anatomy](https://www.z-anatomy.com) by Gauthier Kervyn and contributors ([source](https://github.com/Z-Anatomy/Models-of-human-anatomy)), shared under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Commercial use is allowed if you credit the source and share alike.

Z-Anatomy's own licence notes add that building the model into an app "requires sharing the modified model and the code of this app". Both are here. Keep that in mind if you publish an app of your own that is made from this one.

Z-Anatomy in turn builds on:

- [BodyParts3D](https://dbarchive.biosciencedbc.jp/en/bodyparts3d/lic.html), © The Database Center for Life Science, CC BY 4.0. Both kidneys here come straight from it (files FJ3145 and FJ3147).
- Brainder and White matter, University of Washington
- Cranial Nerves and Foramina, University of Dundee, CAHID, CC BY 4.0

The female body also draws on:

- The pelvis and thigh bones of a scanned woman, from the [Human Reference Atlas](https://humanatlas.io/3d-reference-library) by Kristen Browne and Heidi Schlehlein, HuBMAP, made from the Visible Human data of the National Library of Medicine, CC BY 4.0
- The body shapes of [MakeHuman](https://static.makehumancommunity.org), CC0
- Body measures of women from [ANSUR II](https://www.openlab.psu.edu/ansur2/), and muscle volumes from [Janssen et al. 2000](https://pubmed.ncbi.nlm.nih.gov/10904038/)

Descriptions marked Wikipedia are shortened from English Wikipedia, CC BY-SA 4.0. The typefaces are Schibsted Grotesk and Newsreader, both under the SIL Open Font License.

## Reading behind it

- Light that builds up from shadow maps: [Web3D 2020](https://doi.org/10.1145/3424616.3424697)
- Cinematic anatomy with Gaussian splats, which look superb but cannot be peeled or moved: [arXiv 2404.11285](https://arxiv.org/abs/2404.11285)
- WebGPU in today's browsers: [web.dev](https://web.dev/blog/webgpu-supported-major-browsers), [Chrome 146](https://developer.chrome.com/blog/new-in-webgpu-146)
- Small meshes: [meshoptimizer 1.0](https://zeux.io/2025/12/09/meshoptimizer-v1/)
- How far apart the pubic bones stand in women and men: [PMC5768563](https://pmc.ncbi.nlm.nih.gov/articles/PMC5768563)
- How much the hearts of women and men pump: [PMC5304550](https://pmc.ncbi.nlm.nih.gov/articles/PMC5304550/)
- How the shoulder blade follows the arm: [PMC2841046](https://pmc.ncbi.nlm.nih.gov/articles/PMC2841046/), [PMC2657311](https://pmc.ncbi.nlm.nih.gov/articles/PMC2657311/)
