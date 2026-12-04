// Общие типы UI-слоя. Снапшот и defs из Rust-ядра — нетипизированный JSON
// (границу any держим здесь, а не размазываем по компонентам).
export type Snap = any;
export type Defs = any;
export type Mode = 'select' | 'build' | 'drill' | 'logi' | 'schem';

export interface UiState {
  snap: Snap; defs: Defs; mode: Mode; buildKind: number; dir: number;
  selUnits: number; selBld: number; selLine: number; logiSrc: number;
  paused: boolean; speed: number; over: number;
  techOpen: boolean; schemOpen: boolean; helpOpen: boolean; placingSchem: number;
}

/** Кадр для рендера: камера, снапшот, карта, выборка, призраки и подсказки. */
export interface View {
  cam: { x: number; y: number; zoom: number };
  snap: Snap; map: Uint8Array | null;
  selUnits: Set<number>; selBld: number; selLine: number; logiSrc: number[];
  ghost: { kind: number; tx: number; ty: number; ok: boolean; dir: number } | null;
  rect: { x0: number; y0: number; x1: number; y1: number; kind: string } | null;
  mouse: { wx: number; wy: number };
  links: { ax: number; ay: number; bx: number; by: number; ok: boolean }[];
  time: number;
}
