// Игровой цикл, ввод и режимы. Вся логика правил — в Rust-ядре (wasm.ts); здесь только команды и отображение.
import { loadSim, newSim, tick, cmd, snap, defs, mapBytes, MAP_W as W, MAP_H as H, TILE as T } from './wasm';
import { Renderer, type View } from './render';

export type Mode = 'select' | 'build' | 'drill' | 'logi' | 'schem';
export interface UiState {
  snap: any; defs: any; mode: Mode; buildKind: number; dir: number;
  selUnits: number; selBld: number; selLine: number; logiSrc: number;
  paused: boolean; speed: number; over: number;
  techOpen: boolean; schemOpen: boolean; helpOpen: boolean; placingSchem: number;
}
const SIZE = [3, 1, 2, 2, 2, 2, 3, 2, 2, 2, 3, 1, 1, 2, 1, 1, 2, 2, 1, 2, 2, 1, 2];
const SPAN = [12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 12, 22, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0];

export class Game {
  canvas: HTMLCanvasElement; ctx: CanvasRenderingContext2D; r = new Renderer();
  private mini: HTMLCanvasElement | null = null;
  snap: any = null; defs: any = null; map: Uint8Array | null = null;
  cam = { x: 0, y: 0, zoom: 1 };
  mode: Mode = 'select'; buildKind = -1; dir = 0;
  selUnits = new Set<number>(); selBld = 0; selLine = 0; logiSrc: number[] = [];
  paused = false; speed = 1; over = 0; running = false;
  techOpen = false; schemOpen = false; helpOpen = false; placingSchem = -1;
  private mouse = { sx: 0, sy: 0, wx: 0, wy: 0, inside: false };
  private down: { x: number; y: number; sx: number; sy: number; button: number } | null = null;
  private rect: View['rect'] = null;
  private keys = new Set<string>();
  private tch = { id: -1, moved: false, sx: 0, sy: 0, wx0: 0, wy0: 0, timer: 0, long: false, pinchD: 0, cx: 0, cy: 0 };
  private touchActive = false;
  private raf = 0; private last = 0; private acc = 0; private snapT = 0; private uiT = 0; private time = 0;
  private vw = 800; private vh = 600;
  onUi: (s: UiState) => void; onToast: (t: string) => void; onOver: (o: number, s: any) => void;
  private diff = 1; private seed = 1;

  constructor(canvas: HTMLCanvasElement, onUi: (s: UiState) => void, onToast: (t: string) => void, onOver: (o: number, s: any) => void) {
    this.canvas = canvas; this.ctx = canvas.getContext('2d')!; this.onUi = onUi; this.onToast = onToast; this.onOver = onOver;
    this.resize();
    window.addEventListener('resize', this.resize);
    window.addEventListener('keydown', this.keydown); window.addEventListener('keyup', this.keyup);
    canvas.addEventListener('mousemove', this.mousemove); canvas.addEventListener('mousedown', this.mousedown);
    window.addEventListener('mouseup', this.mouseup); canvas.addEventListener('wheel', this.wheel, { passive: false });
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    canvas.addEventListener('mouseleave', () => { this.mouse.inside = false; });
    window.addEventListener('blur', () => this.keys.clear());
    canvas.addEventListener('touchstart', this.touchstart, { passive: false });
    canvas.addEventListener('touchmove', this.touchmove, { passive: false });
    canvas.addEventListener('touchend', this.touchend, { passive: false });
    canvas.addEventListener('touchcancel', this.touchend, { passive: false });
    canvas.style.touchAction = 'none';
  }
  stop() {
    this.running = false; cancelAnimationFrame(this.raf);
    window.removeEventListener('resize', this.resize); window.removeEventListener('keydown', this.keydown); window.removeEventListener('keyup', this.keyup);
    window.removeEventListener('mouseup', this.mouseup);
    this.canvas.removeEventListener('touchstart', this.touchstart);
    this.canvas.removeEventListener('touchmove', this.touchmove);
    this.canvas.removeEventListener('touchend', this.touchend);
    this.canvas.removeEventListener('touchcancel', this.touchend);
  }
  setMinimap(c: HTMLCanvasElement | null) { this.mini = c; }

  async start(diff: number, seed?: number) {
    this.diff = diff; this.seed = seed ?? ((Math.random() * 1e9) | 0);
    await loadSim();
    newSim(this.seed, diff);
    this.defs = defs(); this.snap = snap(); this.map = mapBytes();
    this.r.updateTerrain(this.map); this.r.updateLight(this.map);
    this.mode = 'select'; this.buildKind = -1; this.selUnits.clear(); this.selBld = 0; this.selLine = 0; this.logiSrc = [];
    this.paused = false; this.speed = 1; this.over = 0; this.techOpen = false; this.schemOpen = false; this.placingSchem = -1; this.acc = 0;
    this.resize();
    const core = this.snap.blds.find((b: any) => b[1] === 0 && b[2] === 0);
    this.cam.zoom = window.innerWidth < 700 ? 0.78 : 1.05;
    if (core) this.centerOn((core[3] + 1.5) * T, (core[4] + 1.5) * T);
    (window as any).__g = this;
    this.running = true; this.last = performance.now();
    cancelAnimationFrame(this.raf); this.raf = requestAnimationFrame(this.loop);
    this.emit();
  }

  private resize = () => {
    const dpr = window.devicePixelRatio || 1; const r = this.canvas.getBoundingClientRect();
    this.vw = Math.max(1, r.width); this.vh = Math.max(1, r.height);
    this.canvas.width = Math.floor(this.vw * dpr); this.canvas.height = Math.floor(this.vh * dpr);
  };
  private clampCam() {
    const vw = this.vw / this.cam.zoom, vh = this.vh / this.cam.zoom;
    this.cam.x = Math.max(-60, Math.min(W * T - vw + 60, this.cam.x)); this.cam.y = Math.max(-60, Math.min(H * T - vh + 60, this.cam.y));
    if (vw > W * T) this.cam.x = (W * T - vw) / 2; if (vh > H * T) this.cam.y = (H * T - vh) / 2;
  }
  centerOn(wx: number, wy: number) { this.cam.x = wx - this.vw / this.cam.zoom / 2; this.cam.y = wy - this.vh / this.cam.zoom / 2; this.clampCam(); }
  centerCore() { const c = this.snap?.blds.find((b: any) => b[1] === 0 && b[2] === 0); if (c) this.centerOn((c[3] + 1.5) * T, (c[4] + 1.5) * T); }
  zoomBy(f: number, sx = this.vw / 2, sy = this.vh / 2) {
    const old = this.cam.zoom; const nz = Math.max(0.32, Math.min(2.4, old * f));
    this.cam.x += sx / old - sx / nz; this.cam.y += sy / old - sy / nz; this.cam.zoom = nz; this.clampCam();
  }

  private loop = (ts: number) => {
    if (!this.running) return;
    const dt = Math.min(0.05, (ts - this.last) / 1000); this.last = ts;
    this.pan(dt);
    if (!this.paused && this.over === 0) {
      this.acc += dt * this.speed; let steps = Math.floor(this.acc * 60);
      if (steps > 6) { steps = 6; this.acc = 0; } else this.acc -= steps / 60;
      if (steps > 0) tick(steps);
    }
    this.snapT += dt;
    if (this.snapT >= 0.085) { this.snapT = 0; this.refresh(); }
    this.time += dt; this.r.step(dt);
    this.r.draw(this.ctx, this.vw, this.vh, this.view(), dt);
    if (this.mini) { const m = this.mini.getContext('2d'); if (m) this.r.drawMinimap(m, this.mini.width, this.map, this.snap, this.cam, this.vw, this.vh); }
    this.uiT += dt; if (this.uiT > 0.16) { this.uiT = 0; this.emit(); }
    this.raf = requestAnimationFrame(this.loop);
  };

  private refresh() {
    const s = snap();
    for (const t of s.toasts) this.onToast(t);
    this.r.onEvents(s.ev, this.cam, this.vw, this.vh);
    this.snap = s; this.map = mapBytes();
    this.r.updateTerrain(this.map); this.r.updateLight(this.map);
    if (s.over && !this.over) { this.over = s.over; this.onOver(s.over, s); }
    for (const id of this.selUnits) if (!s.units.some((u: any) => u[0] === id)) this.selUnits.delete(id);
    if (this.selBld && !s.blds.some((b: any) => b[0] === this.selBld)) this.selBld = 0;
    if (this.selLine && !s.lines.some((l: any) => l[0] === this.selLine)) this.selLine = 0;
  }
  private emit() {
    this.onUi({ snap: this.snap, defs: this.defs, mode: this.mode, buildKind: this.buildKind, dir: this.dir, selUnits: this.selUnits.size, selBld: this.selBld, selLine: this.selLine,
      logiSrc: this.logiSrc.length, paused: this.paused, speed: this.speed, over: this.over, techOpen: this.techOpen, schemOpen: this.schemOpen, helpOpen: this.helpOpen, placingSchem: this.placingSchem });
  }

  private pan(dt: number) {
    const sp = 900 / this.cam.zoom; let dx = 0, dy = 0; const k = this.keys;
    if (k.has('KeyW') || k.has('ArrowUp')) dy -= 1; if (k.has('KeyS') || k.has('ArrowDown')) dy += 1;
    if (k.has('KeyA') || k.has('ArrowLeft')) dx -= 1; if (k.has('KeyD') || k.has('ArrowRight')) dx += 1;
    if (this.mouse.inside && document.hasFocus() && !this.paused && !this.touchActive) {
      const m = this.mouse; const e = 12;
      if (m.sx < e) dx -= 1; if (m.sx > this.vw - e) dx += 1; if (m.sy < e) dy -= 1; if (m.sy > this.vh - e) dy += 1;
    }
    if (dx || dy) { const l = Math.hypot(dx, dy); this.cam.x += (dx / l) * sp * dt; this.cam.y += (dy / l) * sp * dt; this.clampCam(); }
  }
  private upd(e: { clientX: number; clientY: number }) {
    const r = this.canvas.getBoundingClientRect();
    this.mouse.sx = e.clientX - r.left; this.mouse.sy = e.clientY - r.top; this.mouse.inside = true;
    this.mouse.wx = this.cam.x + this.mouse.sx / this.cam.zoom; this.mouse.wy = this.cam.y + this.mouse.sy / this.cam.zoom;
  }
  private tx() { return Math.floor(this.mouse.wx / T); }
  private ty() { return Math.floor(this.mouse.wy / T); }

  private pickBld(wx: number, wy: number, team: number): any {
    for (const b of this.snap.blds) { if (team >= 0 && b[2] !== team) continue; const s = SIZE[b[1]] * T; if (wx >= b[3] * T && wx <= b[3] * T + s && wy >= b[4] * T && wy <= b[4] * T + s) return b; }
    return null;
  }
  private pickUnit(wx: number, wy: number, team: number): any {
    let best: any = null, bd = 0.75 * T;
    for (const u of this.snap.units) { if (team >= 0 && u[2] !== team) continue; const d = Math.hypot(u[3] * T - wx, u[4] * T - wy); if (d < bd) { bd = d; best = u; } }
    return best;
  }
  private pickLine(wx: number, wy: number, team: number): any {
    for (const l of this.snap.lines) { if (l[1] !== team) continue; const pts: number[] = l[5]; for (let k = 2; k < pts.length; k += 2) { const ax = pts[k - 2] * T, ay = pts[k - 1] * T, bx = pts[k] * T, by = pts[k + 1] * T; const l2 = (bx - ax) ** 2 + (by - ay) ** 2; const t = Math.max(0, Math.min(1, ((wx - ax) * (bx - ax) + (wy - ay) * (by - ay)) / (l2 || 1))); if (Math.hypot(ax + (bx - ax) * t - wx, ay + (by - ay) * t - wy) < 9) return l; } }
    return null;
  }
  private los(ax: number, ay: number, bx: number, by: number): boolean {
    if (!this.map) return true; const n = Math.ceil(Math.hypot(bx - ax, by - ay) * 3);
    for (let i = 0; i <= n; i++) { const t = i / (n || 1); const x = Math.floor(ax + (bx - ax) * t), y = Math.floor(ay + (by - ay) * t); if (x < 0 || y < 0 || x >= W || y >= H || this.map[y * W + x] !== 0) return false; }
    return true;
  }
  private canPlace(kind: number, tx: number, ty: number): boolean {
    const s = SIZE[kind]; if (!this.map || !this.defs) return false;
    const N = W * H; let ore = false, lava = false;
    for (let y = 0; y < s; y++) for (let x = 0; x < s; x++) {
      const X = tx + x, Y = ty + y; if (X < 0 || Y < 0 || X >= W || Y >= H) return false;
      const i = Y * W + X; if (this.map[i] !== 0 || !this.map[2 * N + i]) return false;
      if (this.map[N + i] === 6) lava = true; if (this.map[N + i] >= 1 && this.map[N + i] <= 5) ore = true;
      for (const b of this.snap.blds) { const bs = SIZE[b[1]]; if (X >= b[3] && X < b[3] + bs && Y >= b[4] && Y < b[4] + bs) return false; }
    }
    if (kind === 1 && !ore) return false; if (kind === 9 && !lava) return false; if (kind !== 9 && lava) return false;
    return this.afford(kind);
  }
  private afford(kind: number): boolean { const d = this.defs.buildings[kind]; return d.cost.every((c: number[]) => this.snap.stock[c[0]] >= c[1]); }

  private ghostTile() { const s = SIZE[this.buildKind]; return [this.tx() - Math.floor((s - 1) / 2), this.ty() - Math.floor((s - 1) / 2)]; }
  private view(): View {
    let ghost: View['ghost'] = null; const links: View['links'] = [];
    if (this.mode === 'build' && this.buildKind >= 0) {
      const [gx, gy] = this.ghostTile(); const s = SIZE[this.buildKind];
      ghost = { kind: this.buildKind, tx: gx, ty: gy, ok: this.canPlace(this.buildKind, gx, gy), dir: this.dir };
      if (SPAN[this.buildKind]) {
        const ax = gx + s / 2, ay = gy + s / 2;
        for (const b of this.snap.blds) { if (b[2] !== 0 || !SPAN[b[1]]) continue; const bx = b[3] + SIZE[b[1]] / 2, by = b[4] + SIZE[b[1]] / 2; const d = Math.hypot(bx - ax, by - ay); if (d < 30) links.push({ ax, ay, bx, by, ok: d <= Math.min(SPAN[this.buildKind], SPAN[b[1]]) && this.los(ax, ay, bx, by) }); }
      }
    } else if (this.placingSchem >= 0) {
      const sc = this.snap.schems[this.placingSchem];
      if (sc) { ghost = { kind: 19, tx: this.tx() - Math.floor(sc.w / 2), ty: this.ty() - Math.floor(sc.h / 2), ok: true, dir: 0 }; }
    }
    return { cam: this.cam, snap: this.snap, map: this.map, selUnits: this.selUnits, selBld: this.selBld, selLine: this.selLine, logiSrc: this.logiSrc, ghost, rect: this.rect, mouse: this.mouse, links, time: this.time };
  }

  // ── мышь ──
  private mousemove = (e: MouseEvent) => {
    this.touchActive = false; this.upd(e);
    if (this.down) { this.rect = { x0: this.down.x, y0: this.down.y, x1: this.mouse.wx, y1: this.mouse.wy, kind: this.mode === 'select' ? 'sel' : this.mode }; }
  };
  private mousedown = (e: MouseEvent) => {
    if (!this.snap) return; this.upd(e);
    if (e.button === 2) { this.rightClick(e.shiftKey); return; }
    if (e.button !== 0) return;
    if (this.mode === 'build' && this.buildKind >= 0) {
      const [gx, gy] = this.ghostTile();
      const r = cmd({ t: 'place', k: this.buildKind, x: gx, y: gy, d: this.dir });
      if (!r.ok) { this.onToast(r.e || 'Нельзя'); this.r.float(this.mouse.wx, this.mouse.wy - 10, r.e || 'Нельзя', '#f87171'); }
      else if (this.buildKind === 15) { this.dir = (this.dir + 1) % 8; }
      return;
    }
    if (this.placingSchem >= 0) {
      const sc = this.snap.schems[this.placingSchem];
      if (sc) { const r = cmd({ t: 'schem_place', i: this.placingSchem, x: this.tx() - Math.floor(sc.w / 2), y: this.ty() - Math.floor(sc.h / 2) }); if (!r.ok) this.onToast(r.e || 'Нельзя'); else this.onToast(`Схема развёрнута: ${r.d?.n} построек`); }
      return;
    }
    this.down = { x: this.mouse.wx, y: this.mouse.wy, sx: this.mouse.sx, sy: this.mouse.sy, button: e.button };
  };
  private mouseup = (e: MouseEvent) => {
    if (!this.down || e.button !== 0 || !this.snap) { this.down = null; return; }
    this.upd(e);
    const d = this.down; this.down = null; this.rect = null;
    const dragged = Math.hypot(this.mouse.sx - d.sx, this.mouse.sy - d.sy) > 8;
    const x0 = Math.min(d.x, this.mouse.wx), x1 = Math.max(d.x, this.mouse.wx), y0 = Math.min(d.y, this.mouse.wy), y1 = Math.max(d.y, this.mouse.wy);
    const t0x = Math.floor(x0 / T), t0y = Math.floor(y0 / T), t1x = Math.floor(x1 / T), t1y = Math.floor(y1 / T);
    if (this.mode === 'drill') {
      const r = cmd({ t: 'dig', x0: t0x, y0: t0y, x1: t1x, y1: t1y, on: true });
      if (r.d?.blocked) this.onToast(`Обсидиан не поддаётся бурению (${r.d.blocked} кл.)`);
      else if (!r.d?.n) this.onToast('Здесь нечего бурить');
      return;
    }
    if (this.mode === 'schem') {
      const r = cmd({ t: 'schem_save', name: `Схема ${this.snap.schems.length + 1}`, x0: t0x, y0: t0y, x1: t1x, y1: t1y });
      if (r.ok) { this.onToast('Схема сохранена'); this.schemOpen = true; } else this.onToast(r.e || 'Нет построек');
      this.mode = 'select'; return;
    }
    if (this.mode === 'logi') {
      if (dragged) {
        this.logiSrc = this.snap.blds.filter((b: any) => b[2] === 0 && b[1] !== 0 && b[3] + SIZE[b[1]] / 2 >= x0 / T && b[3] + SIZE[b[1]] / 2 <= x1 / T && b[4] + SIZE[b[1]] / 2 >= y0 / T && b[4] + SIZE[b[1]] / 2 <= y1 / T).map((b: any) => b[0]);
        if (!this.logiSrc.length) this.onToast('В рамке нет построек-источников');
      } else {
        const b = this.pickBld(this.mouse.wx, this.mouse.wy, 0);
        if (b && this.logiSrc.length && !this.logiSrc.includes(b[0])) {
          const r = cmd({ t: 'line', s: this.logiSrc, d: b[0], tier: this.snap.tech[1] >= 2 ? 2 : 1 });
          if (r.ok) { this.onToast('Линия проложена'); this.logiSrc = []; } else this.onToast(r.e || 'Нельзя');
        } else if (b) { this.logiSrc = [b[0]]; } else this.logiSrc = [];
      }
      return;
    }
    // режим выбора
    if (dragged) {
      if (!e.shiftKey) this.selUnits.clear();
      for (const u of this.snap.units) { if (u[2] === 0 && u[3] * T >= x0 && u[3] * T <= x1 && u[4] * T >= y0 && u[4] * T <= y1) this.selUnits.add(u[0]); }
      this.selBld = 0; this.selLine = 0;
    } else {
      const u = this.pickUnit(this.mouse.wx, this.mouse.wy, 0);
      if (u) { if (!e.shiftKey) this.selUnits.clear(); this.selUnits.add(u[0]); this.selBld = 0; this.selLine = 0; }
      else {
        const b = this.pickBld(this.mouse.wx, this.mouse.wy, -1);
        if (b && b[2] === 0) { this.selUnits.clear(); this.selBld = b[0]; this.selLine = 0; }
        else if (b && this.selUnits.size) this.attackAt(b[3] + SIZE[b[1]] / 2, b[4] + SIZE[b[1]] / 2, b[0]);
        else {
          const l = this.selUnits.size ? null : this.pickLine(this.mouse.wx, this.mouse.wy, 0);
          if (l) { this.selBld = 0; this.selLine = l[0]; }
          else if (!e.shiftKey) { this.selUnits.clear(); this.selBld = 0; this.selLine = 0; }
        }
      }
    }
    this.emit();
  };
  private rightClick(shift: boolean) {
    if (!this.snap) return;
    if (this.placingSchem >= 0) { this.placingSchem = -1; return; }
    if (this.mode !== 'select') { this.mode = 'select'; this.buildKind = -1; this.emit(); return; }
    if (this.selUnits.size) {
      const ids = [...this.selUnits];
      const eu = this.pickUnit(this.mouse.wx, this.mouse.wy, 1); const eb = this.pickBld(this.mouse.wx, this.mouse.wy, 1);
      if (eb && eb[1] >= 11 && eb[1] <= 13 && ids.some((id) => this.unitKind(id) === 4)) { cmd({ t: 'order', u: ids, k: 'siphon', id: eb[0] }); this.mark('#22d3ee'); return; }
      const el = !eu && !eb ? this.pickLine(this.mouse.wx, this.mouse.wy, 1) : null;
      if (el && ids.some((id) => this.unitKind(id) === 4)) { cmd({ t: 'order', u: ids, k: 'mine', id: el[0] }); this.mark('#ef4444'); return; }
      if (eu) { this.attackAt(eu[3], eu[4], 0); return; }
      if (eb) { this.attackAt(eb[3] + SIZE[eb[1]] / 2, eb[4] + SIZE[eb[1]] / 2, eb[0]); return; }
      cmd({ t: 'order', u: ids, k: shift ? 'move' : 'attack', x: this.mouse.wx / T, y: this.mouse.wy / T });
      this.mark(shift ? '#4ade80' : '#ef4444'); return;
    }
    const b = this.pickBld(this.mouse.wx, this.mouse.wy, 0);
    if (b && b[1] !== 0) { const r = cmd({ t: 'demolish', id: b[0] }); if (!r.ok) this.onToast(r.e || 'Нельзя'); else if (this.selBld === b[0]) this.selBld = 0; }
    else {
      const l = this.pickLine(this.mouse.wx, this.mouse.wy, 0);
      if (l) { const r = cmd({ t: 'line_del', id: l[0] }); if (!r.ok) this.onToast(r.e || 'Нельзя'); else if (this.selLine === l[0]) this.selLine = 0; }
      else { this.selBld = 0; this.selLine = 0; }
    }
    this.emit();
  }
  private unitKind(id: number) { const u = this.snap.units.find((q: any) => q[0] === id); return u ? u[1] : -1; }
  private attackAt(x: number, y: number, _id: number) { cmd({ t: 'order', u: [...this.selUnits], k: 'attack', x, y }); this.mark('#ef4444'); }
  private mark(c: string) { this.r.rings.push({ x: this.mouse.wx, y: this.mouse.wy, r: 26, life: 0.35, color: c }); }

  // ── сенсор: тап = действие, драг = камера/рамка, пинч = зум, долгое нажатие = ПКМ ──
  private touchstart = (e: TouchEvent) => {
    e.preventDefault(); this.touchActive = true;
    if (!this.snap) return;
    const t = e.changedTouches[0];
    if (e.touches.length === 2) {
      this.tch.timer && clearTimeout(this.tch.timer);
      const [a, b] = [e.touches[0], e.touches[1]];
      this.tch.pinchD = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
      this.tch.cx = (a.clientX + b.clientX) / 2; this.tch.cy = (a.clientY + b.clientY) / 2;
      this.tch.id = -1;
      return;
    }
    if (this.tch.id !== -1) return;
    this.tch.id = t.identifier; this.tch.moved = false; this.tch.long = false;
    this.tch.sx = t.clientX; this.tch.sy = t.clientY;
    this.upd(t);
    this.tch.wx0 = this.mouse.wx; this.tch.wy0 = this.mouse.wy;
    this.tch.timer = window.setTimeout(() => {
      if (!this.tch.moved && this.tch.id !== -1) { this.tch.long = true; this.vibrate(25); this.rightClick(false); }
    }, 420);
  };
  private touchmove = (e: TouchEvent) => {
    e.preventDefault();
    if (e.touches.length === 2 && this.tch.pinchD > 0) {
      const [a, b] = [e.touches[0], e.touches[1]];
      const d = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
      const rect = this.canvas.getBoundingClientRect();
      const mx = (a.clientX + b.clientX) / 2 - rect.left, my = (a.clientY + b.clientY) / 2 - rect.top;
      const wx = this.cam.x + mx / this.cam.zoom, wy = this.cam.y + my / this.cam.zoom;
      this.cam.zoom = Math.max(0.32, Math.min(2.4, this.cam.zoom * (d / this.tch.pinchD)));
      this.cam.x = wx - mx / this.cam.zoom; this.cam.y = wy - my / this.cam.zoom;
      this.clampCam();
      this.tch.pinchD = d; this.tch.moved = true;
      return;
    }
    const t = Array.from(e.changedTouches).find((q) => q.identifier === this.tch.id);
    if (!t || this.tch.id === -1) return;
    this.upd(t);
    if (Math.hypot(t.clientX - this.tch.sx, t.clientY - this.tch.sy) > 9) {
      if (!this.tch.moved) { this.tch.timer && clearTimeout(this.tch.timer); this.tch.moved = true; }
      if (this.mode === 'drill' || this.mode === 'schem') {
        this.rect = { x0: this.tch.wx0, y0: this.tch.wy0, x1: this.mouse.wx, y1: this.mouse.wy, kind: this.mode === 'schem' ? 'schem' : 'drill' };
      } else {
        // панорамирование камеры одним пальцем
        this.cam.x = this.cam.x - (t.clientX - this.tch.sx) / this.cam.zoom;
        this.cam.y = this.cam.y - (t.clientY - this.tch.sy) / this.cam.zoom;
        this.tch.sx = t.clientX; this.tch.sy = t.clientY;
        this.clampCam();
      }
    }
  };
  private touchend = (e: TouchEvent) => {
    e.preventDefault();
    const ids = new Set(Array.from(e.touches).map((q) => q.identifier));
    if (this.tch.pinchD > 0 && !Array.from(e.touches).some(() => ids.has(this.tch.id)) && e.touches.length < 2) { this.tch.pinchD = 0; return; }
    const t = Array.from(e.changedTouches).find((q) => q.identifier === this.tch.id);
    this.tch.timer && clearTimeout(this.tch.timer);
    if (!t || this.tch.id === -1) { if (e.touches.length === 0) this.touchActive = false; return; }
    this.tch.id = -1;
    if (e.touches.length === 0) this.touchActive = false;
    if (this.tch.long) { this.tch.long = false; return; }
    if (!this.snap) return;
    this.upd(t);
    const moved = this.tch.moved; this.tch.moved = false; this.rect = null;
    if (this.mode === 'build' && this.buildKind >= 0) {
      if (!moved) {
        const [gx, gy] = this.ghostTile();
        const r = cmd({ t: 'place', k: this.buildKind, x: gx, y: gy, d: this.dir });
        if (!r.ok) { this.onToast(r.e || 'Нельзя'); this.r.float(this.mouse.wx, this.mouse.wy - 10, r.e || 'Нельзя', '#f87171'); }
        else if (this.buildKind === 15) this.dir = (this.dir + 1) % 8;
        this.vibrate(10);
      }
      return;
    }
    if (this.placingSchem >= 0) {
      if (!moved) {
        const sc = this.snap.schems[this.placingSchem];
        if (sc) { const r = cmd({ t: 'schem_place', i: this.placingSchem, x: this.tx() - Math.floor(sc.w / 2), y: this.ty() - Math.floor(sc.h / 2) }); if (!r.ok) this.onToast(r.e || 'Нельзя'); else this.onToast(`Схема развёрнута: ${r.d?.n} построек`); }
      }
      return;
    }
    const x0 = Math.min(this.tch.wx0, this.mouse.wx), x1 = Math.max(this.tch.wx0, this.mouse.wx);
    const y0 = Math.min(this.tch.wy0, this.mouse.wy), y1 = Math.max(this.tch.wy0, this.mouse.wy);
    const t0x = Math.floor(x0 / T), t0y = Math.floor(y0 / T), t1x = Math.floor(x1 / T), t1y = Math.floor(y1 / T);
    if (this.mode === 'drill' && moved) {
      const r = cmd({ t: 'dig', x0: t0x, y0: t0y, x1: t1x, y1: t1y, on: true });
      if (r.d?.blocked) this.onToast(`Обсидиан не поддаётся бурению (${r.d.blocked} кл.)`);
      return;
    }
    if (this.mode === 'drill' && !moved) { cmd({ t: 'dig', x0: this.tx(), y0: this.ty(), x1: this.tx(), y1: this.ty(), on: true }); return; }
    if (this.mode === 'schem' && moved) {
      const r = cmd({ t: 'schem_save', name: `Схема ${this.snap.schems.length + 1}`, x0: t0x, y0: t0y, x1: t1x, y1: t1y });
      if (r.ok) { this.onToast('Схема сохранена'); this.schemOpen = true; } else this.onToast(r.e || 'Нет построек');
      this.mode = 'select'; this.emit(); return;
    }
    if (this.mode === 'logi') {
      if (moved) {
        this.logiSrc = this.snap.blds.filter((b: any) => b[2] === 0 && b[1] !== 0 && b[3] + SIZE[b[1]] / 2 >= x0 / T && b[3] + SIZE[b[1]] / 2 <= x1 / T && b[4] + SIZE[b[1]] / 2 >= y0 / T && b[4] + SIZE[b[1]] / 2 <= y1 / T).map((b: any) => b[0]);
        if (!this.logiSrc.length) this.onToast('В рамке нет построек-источников');
      } else {
        const b = this.pickBld(this.mouse.wx, this.mouse.wy, 0);
        if (b && this.logiSrc.length && !this.logiSrc.includes(b[0])) {
          const r = cmd({ t: 'line', s: this.logiSrc, d: b[0], tier: this.snap.tech[1] >= 2 ? 2 : 1 });
          if (r.ok) { this.onToast('Линия проложена'); this.logiSrc = []; } else this.onToast(r.e || 'Нельзя');
        } else if (b) { this.logiSrc = [b[0]]; this.vibrate(10); } else this.logiSrc = [];
      }
      this.emit(); return;
    }
    if (moved) return; // драг в режиме выбора = панорама
    const u = this.pickUnit(this.mouse.wx, this.mouse.wy, 0);
    if (u) { this.selUnits.clear(); this.selUnits.add(u[0]); this.selBld = 0; this.selLine = 0; this.vibrate(10); }
    else {
      const b = this.pickBld(this.mouse.wx, this.mouse.wy, -1);
      if (b && b[2] === 0) { this.selUnits.clear(); this.selBld = b[0]; this.selLine = 0; this.vibrate(10); }
      else if (b && this.selUnits.size) this.attackAt(b[3] + SIZE[b[1]] / 2, b[4] + SIZE[b[1]] / 2, b[0]);
      else {
        const l = this.selUnits.size ? null : this.pickLine(this.mouse.wx, this.mouse.wy, 0);
        if (l) { this.selBld = 0; this.selLine = l[0]; this.vibrate(10); }
        else { this.selUnits.clear(); this.selBld = 0; this.selLine = 0; }
      }
    }
    this.emit();
  };
  private vibrate(ms: number) { try { navigator.vibrate?.(ms); } catch { /* noop */ } }

  private wheel = (e: WheelEvent) => { e.preventDefault(); this.upd(e); this.zoomBy(e.deltaY < 0 ? 1.12 : 0.89, this.mouse.sx, this.mouse.sy); };

  // ── клавиатура ──
  private keydown = (e: KeyboardEvent) => {
    if (e.repeat) return; this.keys.add(e.code);
    if (this.over) { if (e.code === 'KeyR') this.restart(); return; }
    if (e.code === 'Space') { e.preventDefault(); this.togglePause(); return; }
    if (e.code === 'Escape') { if (this.techOpen || this.schemOpen || this.helpOpen) { this.techOpen = this.schemOpen = this.helpOpen = false; } else if (this.mode !== 'select' || this.placingSchem >= 0) { this.mode = 'select'; this.buildKind = -1; this.placingSchem = -1; } else if (this.selUnits.size || this.selBld || this.selLine) { this.selUnits.clear(); this.selBld = 0; this.selLine = 0; } else this.togglePause(); this.emit(); return; }
    if (e.code === 'Delete' || e.code === 'Backspace') { if ((e.target as HTMLElement)?.tagName !== 'INPUT') { e.preventDefault(); this.deleteSelection(); } return; }
    if (this.paused) return;
    const c = e.code;
    if (c === 'KeyB') { this.setMode('drill'); return; }
    if (c === 'KeyC') { this.setMode('logi'); return; }
    if (c === 'KeyV') { this.selectBuild(this.snap.tech[1] >= 2 ? 12 : 11); return; }
    if (c === 'KeyT') { this.techOpen = !this.techOpen; this.schemOpen = false; this.emit(); return; }
    if (c === 'KeyE') { this.schemOpen = !this.schemOpen; this.techOpen = false; this.emit(); return; }
    if (c === 'KeyQ') { const b = this.pickBld(this.mouse.wx, this.mouse.wy, 0); if (b && this.defs.buildings[b[1]].buildable) this.selectBuild(b[1]); else this.onToast('Пипетка: наведите на свою постройку'); return; }
    if (c === 'KeyR') { this.dir = (this.dir + 1) % 8; this.emit(); return; }
    if (c === 'KeyL') { this.toggleLights(); return; }
    if (c === 'KeyF') { this.setSpeed(this.speed === 1 ? 2 : 1); return; }
    if (c === 'KeyH') { this.centerCore(); return; }
    if (c === 'KeyG') { this.setMode('schem'); return; }
    if (c === 'KeyX' && this.selUnits.size) { this.stopUnits(); return; }
    const k = c.startsWith('Digit') ? c.slice(5) : c.startsWith('Key') ? c.slice(3) : '';
    if (k && this.defs) { const b = this.defs.buildings.find((q: any) => q.key.toUpperCase() === k); if (b) this.selectBuild(b.id); }
  };
  private keyup = (e: KeyboardEvent) => { this.keys.delete(e.code); };

  // ── команды из UI ──
  setMode(m: Mode) { this.mode = this.mode === m ? 'select' : m; this.buildKind = -1; this.placingSchem = -1; this.rect = null; this.emit(); }
  selectBuild(kind: number) {
    if (!this.defs) return; const d = this.defs.buildings[kind];
    if (!d.buildable) return;
    if (d.tech && this.snap.tech[d.tech[0]] < d.tech[1]) { this.onToast(`Нужно исследование: ${this.defs.branches[d.tech[0]]}, ур. ${d.tech[1]}`); return; }
    this.mode = 'build'; this.buildKind = kind; this.placingSchem = -1; this.techOpen = this.schemOpen = false; this.emit();
  }
  togglePause() { if (this.over) return; this.paused = !this.paused; this.emit(); }
  setSpeed(s: number) { this.speed = s; this.emit(); }
  toggleLights() { if (!this.selUnits.size) return; cmd({ t: 'order', u: [...this.selUnits], k: 'lights' }); }
  stopUnits() { cmd({ t: 'order', u: [...this.selUnits], k: 'stop' }); }
  orderDig() { cmd({ t: 'order', u: [...this.selUnits], k: 'dig' }); }
  deleteSelection() {
    if (this.selLine) { const r = cmd({ t: 'line_del', id: this.selLine }); if (!r.ok) this.onToast(r.e || 'Нельзя'); else this.selLine = 0; this.emit(); return; }
    if (this.selBld) { const b = this.snap.blds.find((q: any) => q[0] === this.selBld); if (b && b[1] !== 0 && b[2] === 0) { const r = cmd({ t: 'demolish', id: this.selBld }); if (!r.ok) this.onToast(r.e || 'Нельзя'); else this.selBld = 0; this.emit(); } }
  }
  research(b: number) { cmd({ t: 'research', b }); this.onToast(`Цель исследований: ${this.defs.branches[b]}`); this.emit(); }
  produce(u: number) { if (!this.selBld) return; const r = cmd({ t: 'produce', id: this.selBld, u }); if (!r.ok) this.onToast(r.e || 'Нельзя'); this.emit(); }
  selectAllArmy() { this.selUnits.clear(); for (const u of this.snap.units) if (u[2] === 0 && u[1] !== 0) this.selUnits.add(u[0]); this.selBld = 0; this.emit(); }
  selectDroids() { this.selUnits.clear(); for (const u of this.snap.units) if (u[2] === 0 && u[1] === 0) this.selUnits.add(u[0]); this.selBld = 0; this.emit(); }
  selectCore() { const c = this.snap.blds.find((b: any) => b[1] === 0 && b[2] === 0); if (c) { this.selUnits.clear(); this.selBld = c[0]; this.centerCore(); this.emit(); } }
  schemPlace(i: number) { this.placingSchem = i; this.schemOpen = false; this.mode = 'select'; this.emit(); }
  schemDelete(i: number) { cmd({ t: 'schem_del', i }); this.emit(); }
  restart() { this.start(this.diff); }

  emitUi() { this.emit(); }
  cmd(o: Record<string, unknown>) { return cmd(o); }

  // ── подсказки ──
  hint(): string {
    const s = this.snap; if (!s) return '';
    const has = (k: number) => s.blds.some((b: any) => b[2] === 0 && b[1] === k);
    if (!has(1)) return 'Поставьте Бур [1] на жилу (цветные точки на полу) рядом с Ядром';
    if (!s.lines.some((l: any) => l[1] === 0)) return 'Логистика [C]: кликните по буру, затем по Ядру — проложится конвейер';
    if (!s.dig.length && !has(2)) return 'Бурение [B]: выделите породу — дроиды прокопают зал';
    if (!has(2)) return 'Поставьте Плавильню [2] и подведите к ней линию от буров';
    if (!has(14) && !has(15)) return 'Тьма замедляет и слепит турели: Лампа [5] + Малая опора ЛЭП [4]';
    if (!has(7)) return 'Исследовательский терминал [9] → Технологии [T]';
    if (s.power.dem > s.power.gen) return 'Дефицит энергии: Угольный генератор [3] (нужен уголь с линии)';
    if (!s.enemy.known) return 'Враг далеко и невидим. Пробурите туннель на северо-восток и ведите багги с фарами';
    return 'Штурмуйте ядро врага: танки [0] сами бурят сланец. Режьте их ЛЭП и конвейеры';
  }
}
