// Мост к Rust-ядру симуляции (WASM, C-ABI без импортов). Вся игровая логика — в deep-vein/sim.
import { WASM_BASE64 } from './wasmData';

interface Exports {
  memory: WebAssembly.Memory;
  dvl_new(seed: number, diff: number): void;
  dvl_tick(n: number): void;
  dvl_cmd(ptr: number, len: number): number;
  dvl_snap(): number;
  dvl_defs(): number;
  dvl_bytes(): number;
  dvl_alloc(n: number): number;
}
let ex: Exports | null = null;
const enc = new TextEncoder();
const dec = new TextDecoder();
export const MAP_W = 128;
export const MAP_H = 128;
export const TILE = 32;

export async function loadSim(): Promise<void> {
  if (ex) return;
  const bin = Uint8Array.from(atob(WASM_BASE64), (c) => c.charCodeAt(0));
  const { instance } = await WebAssembly.instantiate(bin, {});
  ex = instance.exports as unknown as Exports;
}
export function newSim(seed: number, diff: number) { ex!.dvl_new(seed >>> 0, diff); }
export function tick(n: number) { ex!.dvl_tick(n); }
function readStr(ptr: number): string {
  const u = new Uint8Array(ex!.memory.buffer, ptr);
  let n = 0;
  while (u[n] !== 0) n++;
  return dec.decode(u.subarray(0, n));
}
export function cmd<T = any>(o: Record<string, unknown>): { ok: boolean; d?: T; e?: string } {
  const b = enc.encode(JSON.stringify(o));
  const p = ex!.dvl_alloc(b.length);
  new Uint8Array(ex!.memory.buffer, p, b.length).set(b);
  return JSON.parse(readStr(ex!.dvl_cmd(p, b.length)));
}
export function snap(): any { return JSON.parse(readStr(ex!.dvl_snap())); }
export function defs(): any { return JSON.parse(readStr(ex!.dvl_defs())); }
/** w*h*5 байт: порода, руда, разведано, свет, видно. */
export function mapBytes(): Uint8Array {
  return new Uint8Array(ex!.memory.buffer, ex!.dvl_bytes(), MAP_W * MAP_H * 5).slice();
}
