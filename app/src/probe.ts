import { Loader } from './body/loader.ts'
const t0 = performance.now()
const log = (...a: unknown[]) => console.log((performance.now() - t0).toFixed(0) + 'ms', ...a)
const gl = location.search.includes('gl')
const mod = gl ? await import('./engine/webgl/engine.js') : await import('./engine/webgpu/engine.js')
await mod.default()
log('wasm')
const c = document.getElementById('c') as HTMLCanvasElement
c.width = innerWidth; c.height = innerHeight
const buf = new Uint8Array(await (await fetch('atlas/atlas.json')).arrayBuffer())
const man = JSON.parse(new TextDecoder().decode(buf))
const e = await mod.Body.create(c, buf, 1)
log('engine')
const l = new Loader()
const lines = await l.load({ url: 'atlas/' + man.lines.file, sizes: man.lines.sizes, streams: [[man.lines.points, 8], [man.lines.points, 8], [man.lines.points, 4], [man.lines.points, 4]] })
e.lines(lines)
log('lines')
await Promise.all(man.systems.map(async (s: any, i: number) => {
  if (!['bone', 'muscle'].includes(s.key)) return
  const d = s.levels[0]
  e.chunk(i, 0, await l.load({ url: 'atlas/' + d.file, sizes: d.sizes, streams: [[d.verts, 8], [d.verts, 8], [d.verts, 8], [d.verts, 4], [d.indices, 0]] }))
  log(s.key)
}))
const looks = new Float32Array(man.count * 4)
man.parts.forEach((p: any, i: number) => { if (['bone', 'muscle', 'artery', 'vein', 'nerve'].includes(p.s)) { looks[i * 4] = 1; if (p.x) looks[p.x * 4] = 1 } })
e.looks(looks, true)
let n = 0
const step = (t: number) => { const a = performance.now(); const r = e.frame(t / 1000); n++; if (n < 4 || !r) log('frame', n, r, (performance.now() - a).toFixed(1)); if (r && n < 12) requestAnimationFrame(step); else { log('done'); (window as any).done = true } }
requestAnimationFrame(step)
;(window as any).shot = () => { e.orbit(0.5, 0); e.frame(performance.now() / 1000); return c.toDataURL('image/png') }
