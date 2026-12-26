/* tslint:disable */
/* eslint-disable */

export class Body {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Activation 0..1 for every measured muscle, in the order of `muscles`
     */
    activate(v: Float32Array | number[]): void;
    /**
     * See `Engine::ahead`
     */
    ahead(on: boolean): void;
    /**
     * Where a joint angle turns the body. Seven numbers per place: centre, axis, share of the angle
     */
    axes(angle: number): Float32Array;
    /**
     * Balls for findings of a known size, eight numbers for each: middle where the atlas has it, radius, the
     * part it goes with, colour. Their parts are numbered on from the last of the atlas.
     */
    beads(v: Float32Array | number[]): void;
    /**
     * Take the heart to a point of its beat; holds there while `vitals` runs at no beats a minute
     */
    beat(share: number): void;
    bounds(solid: boolean): Float32Array;
    /**
     * See `Engine::carry`. Four numbers in for each place, three out
     */
    carry(v: Float32Array | number[], back: boolean): Float32Array;
    centre(part: number): Float32Array;
    /**
     * All of a pack has been handed over: draw with it
     */
    complete(system: number, level: number): void;
    /**
     * `quality`: 0 phone, 1 laptop, 2 desktop. `progress` hears the share of the work that is done, `aside`
     * makes pipelines beside the page; see `gpu::Aside`
     */
    static create(canvas: HTMLCanvasElement, atlas: Uint8Array | number[], quality: number, progress: Function, aside?: Function | null): Promise<Body>;
    /**
     * Settles once everything asked for so far has been drawn
     */
    drawn(): Promise<any>;
    /**
     * Detail and patience: error in pixels, samples in a still, lights per sample (1 or 4)
     */
    effort(error_px: number, samples: number, lights: number): void;
    /**
     * Box around parts as seen from a direction; see `Engine::extent`
     */
    extent(parts: Uint32Array | number[], yaw: number, pitch: number): Float32Array;
    /**
     * Target x, y, z and span that show such a box beside the interface
     */
    fit(e: Float32Array | number[], yaw: number, pitch: number, margin: number): Float32Array;
    fling(vx: number, vy: number): void;
    fly(x: number, y: number, z: number, yaw: number, pitch: number, span: number, secs: number): void;
    /**
     * See `Engine::follow`
     */
    follow(parts: Uint32Array | number[], rest: number): void;
    /**
     * Draw if anything changed. `false` means the picture is finished and nothing was drawn.
     */
    frame(seconds: number): boolean;
    glow(blood: number, nerve: number): void;
    /**
     * Bring out the grain of tissue, a third at a time. `false` when it is there.
     */
    grain(): boolean;
    /**
     * Share of the beat at which the ventricles start to squeeze, and to relax
     */
    heart(squeeze: number, relax: number): void;
    inset(l: number, t: number, r: number, b: number, snap: boolean): void;
    /**
     * World position of a joint, or nothing
     */
    joint(name: string): Float32Array;
    /**
     * Whether something is missing from the last frame that `prepare` can bring
     */
    lacks(): boolean;
    /**
     * Cheaper samples from here on, without starting the picture over
     */
    lighten(error_px: number, lights: number): void;
    /**
     * The centrelines of vessels and nerves. `weave` gives them their walls.
     */
    lines(bytes: Uint8Array | number[]): void;
    lit(): Uint32Array;
    /**
     * Four numbers per part: solid, ghost, highlight, dim
     */
    looks(v: Float32Array | number[], snap: boolean): void;
    /**
     * Places marked on parts, twelve numbers for each: middle and radius of a ball, or a point on a plane
     * and 0; direction of the plane, and the part; colour, and the softness of the edge in metres
     */
    marks(v: Float32Array | number[]): void;
    muscles(): Uint32Array;
    orbit(dx: number, dy: number): void;
    pan(dx: number, dy: number): void;
    /**
     * Phase of the heartbeat and of the breath, 0..1
     */
    phases(): Float32Array;
    /**
     * Part under a point, or -1, followed by the world position touched
     */
    pick(x: number, y: number, tolerance: number): Float32Array;
    /**
     * Where a point that the atlas gives for a part is now
     */
    place(part: number, x: number, y: number, z: number): Float32Array;
    /**
     * Every joint angle at once. See `Engine::plant` for what `feet` does.
     */
    pose(v: Float32Array | number[], feet: number): void;
    /**
     * Get pipelines ready that the first picture did without: all that the last frame lacked, or else one more.
     * Settles once they are there, with whether any are left.
     */
    prepare(): Promise<any>;
    /**
     * Screen x, y and view depth for each world point
     */
    project(p: Float32Array | number[]): Float32Array;
    /**
     * Some of one stream of a geometry pack, from its entry `first` on; see `Engine::put`
     */
    put(system: number, level: number, stream: number, first: number, bytes: Uint8Array | number[]): void;
    resize(w: number, h: number): void;
    rest_length(k: number): number;
    samples(): number;
    /**
     * See `Engine::seat`. The place, and 1 if it lies inside
     */
    seat(part: number, x: number, y: number, z: number, r: number): Float32Array;
    /**
     * The fields that turn the man's body into the woman's, as unpacked
     */
    shape(bytes: Uint8Array | number[]): void;
    /**
     * How far the body has turned into the woman's, 0 to 1
     */
    share(): number;
    /**
     * See `Engine::shown`. A direction is a yaw and a pitch, and gets two numbers.
     */
    shown(parts: Uint32Array | number[], ways: Float32Array | number[]): Float32Array;
    /**
     * See `Engine::signal`. Five numbers per point: x, y, z, distance, part
     */
    signal(nerves: Uint32Array | number[], last: number, segments: Uint32Array | number[], muscle: number, tract: number): Float32Array;
    signal_all(): void;
    /**
     * Metres per second along nerves, as displayed
     */
    speed(nerve: number): void;
    stations(part: number): Float32Array;
    /**
     * Present length of every measured muscle divided by its resting length
     */
    stretch(): Float32Array;
    theme(light: boolean): void;
    tint(part: number, rgb: number): void;
    /**
     * Use what has been prepared once, which is when WebGL does most of the work on it
     */
    try_out(): void;
    /**
     * Turn into the woman (1) or the man (0)
     */
    turn_into(share: number, snap: boolean): void;
    /**
     * Its own colour again
     */
    untint(part: number): void;
    /**
     * target x, y, z, yaw, pitch, span: where the camera is, or is heading
     */
    view(goal: boolean): Float32Array;
    vitals(on: boolean, bpm: number, breaths: number): void;
    /**
     * Hold the nerve signal at a distance along its route, in metres
     */
    wave(metres: number): void;
    /**
     * Build the walls along the next `points` or so. `false` when all are there.
     */
    weave(points: number): boolean;
    zoom(f: number, x: number, y: number): void;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_body_free: (a: number, b: number) => void;
    readonly body_activate: (a: number, b: number, c: number) => void;
    readonly body_ahead: (a: number, b: number) => void;
    readonly body_axes: (a: number, b: number) => [number, number];
    readonly body_beads: (a: number, b: number, c: number) => void;
    readonly body_beat: (a: number, b: number) => void;
    readonly body_bounds: (a: number, b: number) => [number, number];
    readonly body_carry: (a: number, b: number, c: number, d: number) => [number, number];
    readonly body_centre: (a: number, b: number) => [number, number];
    readonly body_complete: (a: number, b: number, c: number) => void;
    readonly body_create: (a: any, b: number, c: number, d: number, e: any, f: number) => any;
    readonly body_drawn: (a: number) => any;
    readonly body_effort: (a: number, b: number, c: number, d: number) => void;
    readonly body_extent: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly body_fit: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly body_fling: (a: number, b: number, c: number) => void;
    readonly body_fly: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly body_follow: (a: number, b: number, c: number, d: number) => void;
    readonly body_frame: (a: number, b: number) => number;
    readonly body_glow: (a: number, b: number, c: number) => void;
    readonly body_grain: (a: number) => number;
    readonly body_heart: (a: number, b: number, c: number) => void;
    readonly body_inset: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly body_joint: (a: number, b: number, c: number) => [number, number];
    readonly body_lacks: (a: number) => number;
    readonly body_lighten: (a: number, b: number, c: number) => void;
    readonly body_lines: (a: number, b: number, c: number) => void;
    readonly body_lit: (a: number) => [number, number];
    readonly body_looks: (a: number, b: number, c: number, d: number) => void;
    readonly body_marks: (a: number, b: number, c: number) => void;
    readonly body_muscles: (a: number) => [number, number];
    readonly body_orbit: (a: number, b: number, c: number) => void;
    readonly body_pan: (a: number, b: number, c: number) => void;
    readonly body_phases: (a: number) => [number, number];
    readonly body_pick: (a: number, b: number, c: number, d: number) => [number, number];
    readonly body_place: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly body_pose: (a: number, b: number, c: number, d: number) => void;
    readonly body_prepare: (a: number) => any;
    readonly body_project: (a: number, b: number, c: number) => [number, number];
    readonly body_put: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly body_resize: (a: number, b: number, c: number) => void;
    readonly body_rest_length: (a: number, b: number) => number;
    readonly body_samples: (a: number) => number;
    readonly body_seat: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly body_shape: (a: number, b: number, c: number) => void;
    readonly body_share: (a: number) => number;
    readonly body_shown: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly body_signal: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly body_signal_all: (a: number) => void;
    readonly body_speed: (a: number, b: number) => void;
    readonly body_stations: (a: number, b: number) => [number, number];
    readonly body_stretch: (a: number) => [number, number];
    readonly body_theme: (a: number, b: number) => void;
    readonly body_tint: (a: number, b: number, c: number) => void;
    readonly body_try_out: (a: number) => void;
    readonly body_turn_into: (a: number, b: number, c: number) => void;
    readonly body_untint: (a: number, b: number) => void;
    readonly body_view: (a: number, b: number) => [number, number];
    readonly body_vitals: (a: number, b: number, c: number, d: number) => void;
    readonly body_wave: (a: number, b: number) => void;
    readonly body_weave: (a: number, b: number) => number;
    readonly body_zoom: (a: number, b: number, c: number, d: number) => void;
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke___js_sys_41329bcc611c4412___Function_fn_wasm_bindgen_2c29b72922a10963___JsValue_____wasm_bindgen_2c29b72922a10963___sys__Undefined___js_sys_41329bcc611c4412___Function_fn_wasm_bindgen_2c29b72922a10963___JsValue_____wasm_bindgen_2c29b72922a10963___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke___wasm_bindgen_2c29b72922a10963___JsValue__core_7d5f0a2ba6a62c33___result__Result_____wasm_bindgen_2c29b72922a10963___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke___wasm_bindgen_2c29b72922a10963___sys__JsNullable_wgpu_3753d1b830cc4343___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_7d5f0a2ba6a62c33___result__Result_____wasm_bindgen_2c29b72922a10963___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke___wasm_bindgen_2c29b72922a10963___sys__JsNullable_wgpu_3753d1b830cc4343___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_7d5f0a2ba6a62c33___result__Result_____wasm_bindgen_2c29b72922a10963___JsError___true__66: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke___wasm_bindgen_2c29b72922a10963___sys__JsNullable_wgpu_3753d1b830cc4343___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_7d5f0a2ba6a62c33___result__Result_____wasm_bindgen_2c29b72922a10963___JsError___true__67: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke___wgpu_3753d1b830cc4343___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke___wgpu_3753d1b830cc4343___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true__65: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_2c29b72922a10963___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
