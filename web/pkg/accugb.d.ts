/* tslint:disable */
/* eslint-disable */

export class Emulator {
    free(): void;
    [Symbol.dispose](): void;
    clear_sram_dirty(): void;
    export_bess(): Uint8Array;
    frame_buffer_len(): number;
    frame_buffer_ptr(): number;
    frame_height(): number;
    frame_width(): number;
    import_bess(data: Uint8Array): boolean;
    is_cgb(): boolean;
    is_pocket_camera(): boolean;
    is_sgb(): boolean;
    load_sram(data: Uint8Array): void;
    load_state(data: Uint8Array): boolean;
    constructor(rom_bytes: Uint8Array, hardware_mode: number, boot_mode: number);
    redraw(): void;
    reset(): void;
    rumble_on(): boolean;
    run_frame(): void;
    save_sram(): Uint8Array;
    save_state(): Uint8Array;
    set_button(button: number, pressed: boolean): void;
    set_camera_frame(frame: Uint8Array): void;
    set_frame_blend(mode: number): void;
    set_gb_palette(mode: number): void;
    set_gbc_color_correction(mode: number): void;
    set_highpass_mode(mode: number): void;
    set_sample_rate(sample_rate_hz: number): void;
    set_sgb_border(enabled: boolean): void;
    set_workboy_enabled(enabled: boolean): void;
    sram_dirty(): boolean;
    take_audio_samples(): Float32Array;
    take_print_jobs(): Uint8Array;
    title(): string;
    workboy_enabled(): boolean;
    workboy_set_key(key: number): void;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_emulator_free: (a: number, b: number) => void;
    readonly emulator_clear_sram_dirty: (a: number) => void;
    readonly emulator_export_bess: (a: number) => [number, number];
    readonly emulator_frame_buffer_len: (a: number) => number;
    readonly emulator_frame_buffer_ptr: (a: number) => number;
    readonly emulator_frame_height: (a: number) => number;
    readonly emulator_frame_width: (a: number) => number;
    readonly emulator_import_bess: (a: number, b: number, c: number) => number;
    readonly emulator_is_cgb: (a: number) => number;
    readonly emulator_is_pocket_camera: (a: number) => number;
    readonly emulator_is_sgb: (a: number) => number;
    readonly emulator_load_sram: (a: number, b: number, c: number) => void;
    readonly emulator_load_state: (a: number, b: number, c: number) => number;
    readonly emulator_new: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly emulator_redraw: (a: number) => void;
    readonly emulator_reset: (a: number) => void;
    readonly emulator_rumble_on: (a: number) => number;
    readonly emulator_run_frame: (a: number) => void;
    readonly emulator_save_sram: (a: number) => [number, number];
    readonly emulator_save_state: (a: number) => [number, number];
    readonly emulator_set_button: (a: number, b: number, c: number) => void;
    readonly emulator_set_camera_frame: (a: number, b: number, c: number) => void;
    readonly emulator_set_frame_blend: (a: number, b: number) => void;
    readonly emulator_set_gb_palette: (a: number, b: number) => void;
    readonly emulator_set_gbc_color_correction: (a: number, b: number) => void;
    readonly emulator_set_highpass_mode: (a: number, b: number) => void;
    readonly emulator_set_sample_rate: (a: number, b: number) => void;
    readonly emulator_set_sgb_border: (a: number, b: number) => void;
    readonly emulator_set_workboy_enabled: (a: number, b: number) => void;
    readonly emulator_sram_dirty: (a: number) => number;
    readonly emulator_take_audio_samples: (a: number) => [number, number];
    readonly emulator_take_print_jobs: (a: number) => [number, number];
    readonly emulator_title: (a: number) => [number, number];
    readonly emulator_workboy_enabled: (a: number) => number;
    readonly emulator_workboy_set_key: (a: number, b: number) => void;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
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
