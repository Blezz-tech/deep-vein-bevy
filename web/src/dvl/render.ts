// Рендер мира Deep Vein Logistics: тайлы породы, динамический свет с тенями, здания, свободные конвейеры, ЛЭП, юниты.
import { MAP_W as W, MAP_H as H, TILE as T } from './wasm';

const S = 8; // пикселей на тайл в текстуре рельефа
export const BCOL = ['#38bdf8', '#f59e0b', '#fb923c', '#22d3ee', '#cbd5e1', '#f87171', '#4ade80', '#c084fc', '#eab308', '#f97316', '#a78bfa',
  '#94a3b8', '#7dd3fc', '#34d399', '#fde68a', '#fef08a', '#60a5fa', '#fb7185', '#78716c', '#a8a29e', '#2dd4bf', '#ef4444', '#84cc16'];
export const ICOL = ['#b45309', '#1f2937', '#ea580c', '#67e8f9', '#e2e8f0', '#f1f5f9', '#fb923c', '#94a3b8', '#34d399', '#ef4444', '#facc15', '#a3e635', '#f472b6'];
const ORE_COL = ['', '#d97706', '#0f172a', '#f97316', '#67e8f9', '#e2e8f0', '#fb923c'];

export interface View {
  cam: { x: number; y: number; zoom: number };
  snap: any; map: Uint8Array | null;
  selUnits: Set<number>; selBld: number; selLine: number; logiSrc: number[];
  ghost: { kind: number; tx: number; ty: number; ok: boolean; dir: number } | null;
  rect: { x0: number; y0: number; x1: number; y1: number; kind: string } | null;
  mouse: { wx: number; wy: number };
  links: { ax: number; ay: number; bx: number; by: number; ok: boolean }[];
  time: number;
}
interface P { x: number; y: number; vx: number; vy: number; life: number; max: number; size: number; color: string; glow: boolean }

export class Renderer {
  albedo = document.createElement('canvas');
  private actx: CanvasRenderingContext2D;
  private sig = new Uint32Array(W * H).fill(0xffffffff);
  light = document.createElement('canvas');
  private lctx: CanvasRenderingContext2D;
  private limg: ImageData;
  particles: P[] = [];
  tracers: { x0: number; y0: number; x1: number; y1: number; life: number; flame: boolean; team: number }[] = [];
  rings: { x: number; y: number; r: number; life: number; color: string }[] = [];
  floats: { x: number; y: number; text: string; life: number; color: string }[] = [];
  shake = 0;
  private upos = new Map<number, { x: number; y: number; ang: number }>();

  constructor() {
    this.albedo.width = W * S; this.albedo.height = H * S;
    this.actx = this.albedo.getContext('2d')!;
    this.light.width = W * 2; this.light.height = H * 2;
    this.lctx = this.light.getContext('2d')!;
    this.limg = this.lctx.createImageData(W * 2, H * 2);
  }

  private hash(x: number, y: number) { let h = (x * 374761393 + y * 668265263) | 0; h = (h ^ (h >>> 13)) * 1274126177; return ((h ^ (h >>> 16)) >>> 0) % 1000; }

  updateTerrain(map: Uint8Array) {
    const N = W * H; const rock = map.subarray(0, N), ore = map.subarray(N, 2 * N), ex = map.subarray(2 * N, 3 * N);
    const c = this.actx;
    for (let i = 0; i < N; i++) {
      const below = i + W < N ? rock[i + W] : 1;
      const sg = rock[i] | (ore[i] << 3) | (ex[i] << 7) | ((below === 0 ? 1 : 0) << 8) | ((i % W === 0 ? 1 : 0) << 9);
      if (sg === this.sig[i]) continue;
      this.sig[i] = sg;
      const x = i % W, y = (i / W) | 0; const px = x * S, py = y * S; const n = this.hash(x, y);
      if (!ex[i]) { c.fillStyle = '#04050a'; c.fillRect(px, py, S, S); continue; }
      const r = rock[i]; const o = ore[i];
      if (r === 0) {
        if (o === 6) { c.fillStyle = '#ea580c'; c.fillRect(px, py, S, S); c.fillStyle = '#fde047'; c.fillRect(px + 2, py + 2, 3, 3); c.fillStyle = '#9a3412'; c.fillRect(px + 5, py + 5, 2, 2); continue; }
        const v = 44 + (n % 12);
        c.fillStyle = `rgb(${v + 12},${v + 4},${v - 4})`; c.fillRect(px, py, S, S);
        c.fillStyle = 'rgba(0,0,0,0.22)'; c.fillRect(px, py + S - 1, S, 1); c.fillRect(px + S - 1, py, 1, S);
        if (n > 900) { c.fillStyle = 'rgba(0,0,0,0.25)'; c.fillRect(px + (n % 5), py + (n % 4), 2, 2); }
        if (o > 0) { c.fillStyle = ORE_COL[o]; c.fillRect(px + 1, py + 1, 3, 3); c.fillRect(px + 4, py + 4, 3, 2); c.fillRect(px + 2, py + 5, 2, 2); }
      } else {
        c.fillStyle = r === 1 ? `rgb(${58 + (n % 8)},${51 + (n % 7)},${45 + (n % 6)})` : r === 2 ? `rgb(${70 + (n % 8)},${73 + (n % 8)},${84 + (n % 8)})` : `rgb(${26 + (n % 6)},${20 + (n % 5)},${34 + (n % 8)})`;
        c.fillRect(px, py, S, S);
        c.fillStyle = 'rgba(255,255,255,0.07)'; c.fillRect(px, py, S, 1); c.fillRect(px, py, 1, S);
        c.fillStyle = 'rgba(0,0,0,0.28)'; c.fillRect(px, py + S - 1, S, 1); c.fillRect(px + S - 1, py, 1, S);
        if (below === 0) { c.fillStyle = r === 3 ? 'rgba(148,163,184,0.22)' : 'rgba(255,255,255,0.16)'; c.fillRect(px, py + 5, S, 3); }
        if (r === 3 && n > 820) { c.fillStyle = 'rgba(192,132,252,0.5)'; c.fillRect(px + (n % 6), py + (n % 5), 1, 1); }
        if (o > 0) {
          c.fillStyle = ORE_COL[o];
          c.fillRect(px + 1, py + 2, 2, 2); c.fillRect(px + 4, py + 1, 2, 2); c.fillRect(px + 3, py + 4, 2, 2);
          c.fillStyle = 'rgba(255,255,255,0.35)'; c.fillRect(px + 1, py + 2, 1, 1); c.fillRect(px + 4, py + 1, 1, 1);
        }
      }
    }
  }

  updateLight(map: Uint8Array) {
    const N = W * H; const ex = map.subarray(2 * N, 3 * N), li = map.subarray(3 * N, 4 * N);
    const d = this.limg.data;
    for (let i = 0; i < N; i++) {
      const L = li[i] / 255; const vis = Math.max(L, ex[i] ? 0.045 : 0);
      const r = 5 + 250 * L, g = 7 + 205 * L, b = 16 + 150 * L, a = (1 - vis) * 255;
      const x = (i % W) * 2, y = ((i / W) | 0) * 2; const k = (y * W * 2 + x) * 4;
      for (let q = 0; q < 4; q++) { const o = k + q * 4; d[o] = r; d[o + 1] = g; d[o + 2] = b; d[o + 3] = a; }
    }
    this.lctx.putImageData(this.limg, 0, 0);
  }

  burst(x: number, y: number, n: number, color: string, speed: number, life: number, size: number, glow = true) {
    for (let i = 0; i < n && this.particles.length < 700; i++) {
      const a = Math.random() * 6.283, s = speed * (0.3 + Math.random() * 0.7);
      this.particles.push({ x, y, vx: Math.cos(a) * s, vy: Math.sin(a) * s, life: life * (0.6 + Math.random() * 0.7), max: life, size: size * (0.6 + Math.random() * 0.8), color, glow });
    }
  }

  onEvents(ev: any[], cam: { x: number; y: number; zoom: number }, vw: number, vh: number) {
    const near = (x: number, y: number) => x > cam.x - 100 && x < cam.x + vw / cam.zoom + 100 && y > cam.y - 100 && y < cam.y + vh / cam.zoom + 100;
    for (const e of ev) {
      const x = e[1] * T, y = e[2] * T;
      if (e[0] === 0) {
        const x1 = e[3] * T, y1 = e[4] * T;
        if (!near(x, y)) continue;
        this.tracers.push({ x0: x, y0: y, x1, y1, life: 0.12, flame: e[5] === 1, team: 0 });
        if (e[5] === 1) this.burst(x1, y1, 6, '#fb923c', 120, 0.3, 4);
        else this.burst(x, y, 2, '#fef08a', 90, 0.12, 2);
      } else if (e[0] === 1) {
        const r = e[3] || 1;
        if (!near(x, y)) continue;
        this.burst(x, y, Math.round(14 * r), '#fb923c', 220 * Math.sqrt(r), 0.5, 3.5);
        this.burst(x, y, Math.round(8 * r), '#fef08a', 160 * Math.sqrt(r), 0.35, 2.5);
        this.burst(x, y, Math.round(8 * r), '#57534e', 70, 1.0, 5, false);
        this.rings.push({ x, y, r: 40 * r, life: 0.4, color: '#fed7aa' });
        this.shake = Math.min(1, this.shake + 0.12 * r + 0.05);
      } else if (e[0] === 2) { if (near(x, y)) this.burst(x + 16, y + 16, 2, '#a8a29e', 80, 0.35, 2.5, false); }
      else if (e[0] === 3) { if (near(x, y)) this.burst(x, y, 10, '#fbbf24', 110, 0.4, 2.5); }
      else if (e[0] === 5) { if (near(x, y)) this.burst(x + 16, y + 16, 12, '#78716c', 90, 0.7, 4, false); }
    }
  }

  float(x: number, y: number, text: string, color: string) { this.floats.push({ x, y, text, life: 1.4, color }); }

  step(dt: number) {
    this.shake = Math.max(0, this.shake - dt * 1.8);
    for (const p of this.particles) { p.life -= dt; const d = 1 - Math.min(0.9, 2.2 * dt); p.vx *= d; p.vy *= d; p.x += p.vx * dt; p.y += p.vy * dt; }
    this.particles = this.particles.filter((p) => p.life > 0);
    for (const t of this.tracers) t.life -= dt; this.tracers = this.tracers.filter((t) => t.life > 0);
    for (const r of this.rings) r.life -= dt; this.rings = this.rings.filter((r) => r.life > 0);
    for (const f of this.floats) { f.life -= dt; f.y -= 26 * dt; } this.floats = this.floats.filter((f) => f.life > 0);
  }

  private lineAt(pts: number[], off: number): [number, number] {
    let d = off;
    for (let k = 2; k < pts.length; k += 2) {
      const l = Math.hypot(pts[k] - pts[k - 2], pts[k + 1] - pts[k - 1]);
      if (d <= l || k + 2 >= pts.length) { const t = l > 0 ? Math.min(1, d / l) : 0; return [pts[k - 2] + (pts[k] - pts[k - 2]) * t, pts[k - 1] + (pts[k + 1] - pts[k - 1]) * t]; }
      d -= l;
    }
    return [pts[0], pts[1]];
  }

  draw(ctx: CanvasRenderingContext2D, vw: number, vh: number, v: View, dt: number) {
    const { cam, snap } = v; const z = cam.zoom; const t = v.time;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = '#030407'; ctx.fillRect(0, 0, ctx.canvas.width, ctx.canvas.height);
    const sh = this.shake * this.shake * 14; const dpr = window.devicePixelRatio || 1;
    ctx.setTransform(z * dpr, 0, 0, z * dpr, (-cam.x + (Math.random() - 0.5) * sh) * z * dpr, (-cam.y + (Math.random() - 0.5) * sh) * z * dpr);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(this.albedo, 0, 0, W * S, H * S, 0, 0, W * T, H * T);
    if (!snap) return;
    const x0 = cam.x - 64, y0 = cam.y - 64, x1 = cam.x + vw / z + 64, y1 = cam.y + vh / z + 64;
    const vis = (x: number, y: number) => x > x0 && x < x1 && y > y0 && y < y1;

    // метки бурения
    if (snap.dig) {
      ctx.fillStyle = 'rgba(251,146,60,0.28)'; ctx.strokeStyle = 'rgba(251,146,60,0.9)'; ctx.lineWidth = 1.5;
      for (const i of snap.dig) { const x = (i % W) * T, y = ((i / W) | 0) * T; if (!vis(x, y)) continue; ctx.fillRect(x + 2, y + 2, T - 4, T - 4); ctx.strokeRect(x + 3, y + 3, T - 6, T - 6); }
    }
    // свободные конвейеры
    ctx.lineCap = 'round'; ctx.lineJoin = 'round';
    for (const l of snap.lines) {
      const pts: number[] = l[5]; if (pts.length < 4) continue;
      const enemy = l[1] === 1;
      ctx.beginPath(); ctx.moveTo(pts[0] * T, pts[1] * T);
      for (let k = 2; k < pts.length; k += 2) ctx.lineTo(pts[k] * T, pts[k + 1] * T);
      ctx.strokeStyle = 'rgba(0,0,0,0.55)'; ctx.lineWidth = l[2] === 2 ? 15 : 12; ctx.stroke();
      ctx.strokeStyle = enemy ? '#5b2320' : '#44403c'; ctx.lineWidth = l[2] === 2 ? 11 : 8; ctx.stroke();
      ctx.strokeStyle = l[3] < 60 ? '#fca5a5' : enemy ? '#dc2626' : '#f59e0b'; ctx.lineWidth = 1.5; ctx.setLineDash([6, 10]); ctx.lineDashOffset = -t * (l[2] === 2 ? 60 : 40); ctx.stroke(); ctx.setLineDash([]);
    }
    // выбранная линия: подсветка и маркеры концов (синий — исток, зелёный — приёмник)
    if (v.selLine) {
      const l = snap.lines.find((q: any) => q[0] === v.selLine);
      if (l) {
        const pts: number[] = l[5];
        ctx.beginPath(); ctx.moveTo(pts[0] * T, pts[1] * T);
        for (let k = 2; k < pts.length; k += 2) ctx.lineTo(pts[k] * T, pts[k + 1] * T);
        ctx.strokeStyle = 'rgba(56,189,248,0.8)'; ctx.lineWidth = 15; ctx.stroke();
        ctx.strokeStyle = '#e0f2fe'; ctx.lineWidth = 2; ctx.setLineDash([8, 6]); ctx.lineDashOffset = -t * 50; ctx.stroke(); ctx.setLineDash([]);
        ctx.fillStyle = '#38bdf8'; ctx.beginPath(); ctx.arc(pts[0] * T, pts[1] * T, 6, 0, 6.283); ctx.fill();
        ctx.fillStyle = '#4ade80'; ctx.beginPath(); ctx.arc(pts[pts.length - 2] * T, pts[pts.length - 1] * T, 6, 0, 6.283); ctx.fill();
      }
    }
    // ЛЭП: провисающие кабели с импульсами тока
    for (const c of snap.cables) {
      const ax = c[0] * T, ay = c[1] * T, bx = c[2] * T, by = c[3] * T; if (!vis(ax, ay) && !vis(bx, by)) continue;
      const d = Math.hypot(bx - ax, by - ay); const mx = (ax + bx) / 2, my = (ay + by) / 2 + d * 0.07;
      const ratio = c[5] > 0 ? c[4] / c[5] : 0; const hot = c[7]; const siph = c[8] === 1;
      ctx.beginPath(); ctx.moveTo(ax, ay); ctx.quadraticCurveTo(mx, my, bx, by);
      ctx.strokeStyle = siph ? '#ef4444' : hot > 0.5 ? '#f97316' : ratio > 0.85 ? '#fbbf24' : c[6] === 0 ? '#94a3b8' : 'rgba(148,163,184,0.55)';
      ctx.lineWidth = c[6] === 0 ? 2.5 : 1.2; ctx.stroke();
      if (c[6] === 0 || siph) {
        const n = Math.max(1, Math.round(d / 90));
        for (let k = 0; k < n; k++) {
          const u = ((t * (siph ? -0.5 : 0.6) + k / n) % 1 + 1) % 1; const q = 1 - u;
          const px = q * q * ax + 2 * q * u * mx + u * u * bx, py = q * q * ay + 2 * q * u * my + u * u * by;
          ctx.fillStyle = siph ? '#fecaca' : '#e0f2fe'; ctx.beginPath(); ctx.arc(px, py, siph ? 3 : 2, 0, 6.283); ctx.fill();
        }
      }
    }
    // здания
    for (const b of snap.blds) this.drawBuilding(ctx, b, t, vis);
    // ресурсы на линиях
    for (const l of snap.lines) {
      const pts: number[] = l[5];
      for (const it of l[6]) {
        const [ix, iy] = this.lineAt(pts, it[1] + (l[2] === 2 ? 3 : 2) * 0);
        if (!vis(ix * T, iy * T)) continue;
        ctx.fillStyle = 'rgba(0,0,0,0.5)'; ctx.fillRect(ix * T - 5, iy * T - 3, 11, 9);
        ctx.fillStyle = ICOL[it[0]]; ctx.fillRect(ix * T - 4, iy * T - 4, 9, 7);
        ctx.fillStyle = 'rgba(255,255,255,0.45)'; ctx.fillRect(ix * T - 4, iy * T - 4, 9, 2);
      }
    }
    // юниты
    const seen = new Set<number>();
    for (const u of snap.units) {
      const id = u[0]; seen.add(id);
      let p = this.upos.get(id);
      if (!p) { p = { x: u[3] * T, y: u[4] * T, ang: u[5] }; this.upos.set(id, p); }
      const k = Math.min(1, dt * 14); p.x += (u[3] * T - p.x) * k; p.y += (u[4] * T - p.y) * k;
      let da = u[5] - p.ang; while (da > Math.PI) da -= 6.283; while (da < -Math.PI) da += 6.283; p.ang += da * k;
      if (!vis(p.x, p.y)) continue;
      this.drawUnit(ctx, u, p, t, v.selUnits.has(id));
    }
    for (const id of this.upos.keys()) if (!seen.has(id)) this.upos.delete(id);
    // трассеры, частицы, кольца
    ctx.globalCompositeOperation = 'lighter';
    for (const tr of this.tracers) {
      ctx.strokeStyle = tr.flame ? '#fb923c' : '#fef08a'; ctx.lineWidth = tr.flame ? 5 : 2; ctx.globalAlpha = Math.min(1, tr.life * 10);
      ctx.beginPath(); ctx.moveTo(tr.x0, tr.y0); ctx.lineTo(tr.x1, tr.y1); ctx.stroke();
    }
    for (const p of this.particles) {
      if (!p.glow) continue;
      ctx.globalAlpha = Math.max(0, p.life / p.max); ctx.fillStyle = p.color; ctx.beginPath(); ctx.arc(p.x, p.y, p.size * (0.5 + 0.5 * p.life / p.max), 0, 6.283); ctx.fill();
    }
    ctx.globalCompositeOperation = 'source-over'; ctx.globalAlpha = 1;
    for (const p of this.particles) { if (p.glow) continue; ctx.globalAlpha = Math.max(0, (p.life / p.max) * 0.7); ctx.fillStyle = p.color; ctx.fillRect(p.x - p.size / 2, p.y - p.size / 2, p.size, p.size); }
    ctx.globalAlpha = 1;
    for (const r of this.rings) { ctx.strokeStyle = r.color; ctx.globalAlpha = r.life / 0.4; ctx.lineWidth = 3 * (r.life / 0.4) + 1; ctx.beginPath(); ctx.arc(r.x, r.y, r.r * (1 - r.life / 0.4), 0, 6.283); ctx.stroke(); ctx.globalAlpha = 1; }

    // ── тьма и свет поверх мира ──
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(this.light, 0, 0, W * 2, H * 2, 0, 0, W * T, H * T);

    // ── интерфейс в мире (виден и в темноте) ──
    ctx.lineWidth = 2 / z;
    for (const id of v.selUnits) { const p = this.upos.get(id); if (p) { ctx.strokeStyle = '#4ade80'; ctx.beginPath(); ctx.arc(p.x, p.y, 17, 0, 6.283); ctx.stroke(); } }
    if (v.selBld) { const b = snap.blds.find((q: any) => q[0] === v.selBld); if (b) { ctx.strokeStyle = '#4ade80'; ctx.setLineDash([6, 4]); ctx.strokeRect(b[3] * T - 4, b[4] * T - 4, b[5] * 0 + 0 + (this.sizeOf(b[1]) * T) + 8, this.sizeOf(b[1]) * T + 8); ctx.setLineDash([]); } }
    if (v.logiSrc.length) {
      let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9;
      for (const id of v.logiSrc) { const b = snap.blds.find((q: any) => q[0] === id); if (!b) continue; const s = this.sizeOf(b[1]) * T; ctx.strokeStyle = '#38bdf8'; ctx.strokeRect(b[3] * T - 3, b[4] * T - 3, s + 6, s + 6); x0 = Math.min(x0, b[3] * T); y0 = Math.min(y0, b[4] * T); x1 = Math.max(x1, b[3] * T + s); y1 = Math.max(y1, b[4] * T + s); }
      if (x1 > x0) { ctx.fillStyle = 'rgba(56,189,248,0.22)'; ctx.fillRect(x0, (y0 + y1) / 2 - 7, x1 - x0, 14); ctx.strokeStyle = '#38bdf8'; ctx.strokeRect(x0, (y0 + y1) / 2 - 7, x1 - x0, 14); }
      ctx.strokeStyle = 'rgba(56,189,248,0.8)'; ctx.setLineDash([5, 5]); ctx.beginPath(); ctx.moveTo((x0 + x1) / 2, (y0 + y1) / 2); ctx.lineTo(v.mouse.wx, v.mouse.wy); ctx.stroke(); ctx.setLineDash([]);
    }
    for (const l of v.links) { ctx.strokeStyle = l.ok ? '#4ade80' : '#ef4444'; ctx.lineWidth = 2.5 / z; ctx.setLineDash(l.ok ? [] : [6, 5]); ctx.beginPath(); ctx.moveTo(l.ax * T, l.ay * T); ctx.lineTo(l.bx * T, l.by * T); ctx.stroke(); ctx.setLineDash([]); }
    if (v.ghost) {
      const g = v.ghost; const s = this.sizeOf(g.kind) * T; const gx = g.tx * T, gy = g.ty * T;
      ctx.fillStyle = g.ok ? 'rgba(74,222,128,0.28)' : 'rgba(239,68,68,0.28)'; ctx.fillRect(gx, gy, s, s);
      ctx.strokeStyle = g.ok ? '#4ade80' : '#ef4444'; ctx.lineWidth = 2 / z; ctx.strokeRect(gx, gy, s, s);
      if (g.kind === 15) { const a = g.dir * Math.PI / 4; ctx.strokeStyle = '#fde68a'; ctx.lineWidth = 3 / z; ctx.beginPath(); ctx.moveTo(gx + s / 2, gy + s / 2); ctx.lineTo(gx + s / 2 + Math.cos(a) * 160, gy + s / 2 + Math.sin(a) * 160); ctx.stroke(); }
    }
    if (v.rect) {
      const r = v.rect; const col = r.kind === 'drill' ? '251,146,60' : r.kind === 'schem' ? '56,189,248' : r.kind === 'logi' ? '56,189,248' : '74,222,128';
      ctx.fillStyle = `rgba(${col},0.14)`; ctx.fillRect(Math.min(r.x0, r.x1), Math.min(r.y0, r.y1), Math.abs(r.x1 - r.x0), Math.abs(r.y1 - r.y0));
      ctx.strokeStyle = `rgb(${col})`; ctx.lineWidth = 2 / z; ctx.setLineDash([7, 5]); ctx.strokeRect(Math.min(r.x0, r.x1), Math.min(r.y0, r.y1), Math.abs(r.x1 - r.x0), Math.abs(r.y1 - r.y0)); ctx.setLineDash([]);
    }
    ctx.font = `bold ${13 / Math.max(0.6, Math.min(1.4, z))}px sans-serif`; ctx.textAlign = 'center';
    for (const f of this.floats) { ctx.globalAlpha = Math.min(1, f.life); ctx.strokeStyle = 'rgba(0,0,0,0.85)'; ctx.lineWidth = 3; ctx.strokeText(f.text, f.x, f.y); ctx.fillStyle = f.color; ctx.fillText(f.text, f.x, f.y); }
    ctx.globalAlpha = 1;
  }

  sizeOf(kind: number) { return [3, 1, 2, 2, 2, 2, 3, 2, 2, 2, 3, 1, 1, 2, 1, 1, 2, 2, 1, 2, 2, 1, 2][kind] || 1; }

  private drawBuilding(ctx: CanvasRenderingContext2D, b: any, t: number, vis: (x: number, y: number) => boolean) {
    const kind = b[1], team = b[2]; const s = this.sizeOf(kind) * T; const x = b[3] * T, y = b[4] * T;
    if (!vis(x, y) && !vis(x + s, y + s)) return;
    const cx = x + s / 2, cy = y + s / 2; const sc = Math.min(1, 0.4 + b[17] * 2.2);
    ctx.save(); ctx.translate(cx, cy); ctx.scale(sc, sc); ctx.translate(-s / 2, -s / 2);
    ctx.fillStyle = 'rgba(0,0,0,0.4)'; ctx.fillRect(3, 5, s, s);
    ctx.fillStyle = '#1c1917'; ctx.fillRect(0, 0, s, s);
    ctx.fillStyle = BCOL[kind]; ctx.globalAlpha = 0.28; ctx.fillRect(2, 2, s - 4, s - 4); ctx.globalAlpha = 1;
    ctx.fillStyle = 'rgba(255,255,255,0.1)'; ctx.fillRect(2, 2, s - 4, 3);
    const on = b[8] > 0.3 || kind === 0 || kind === 18 || kind === 19 || kind === 11 || kind === 12;
    const col = on ? BCOL[kind] : '#57534e';
    ctx.fillStyle = col; ctx.strokeStyle = col; ctx.lineWidth = 3;
    switch (kind) {
      case 0: { const p = 0.6 + 0.4 * Math.sin(t * 2.4); ctx.globalAlpha = 0.5 + 0.5 * p; ctx.beginPath(); ctx.arc(s / 2, s / 2, 20 + p * 3, 0, 6.283); ctx.fill(); ctx.globalAlpha = 1; ctx.fillStyle = '#fff'; ctx.beginPath(); ctx.arc(s / 2, s / 2, 7, 0, 6.283); ctx.fill(); break; }
      case 1: { ctx.save(); ctx.translate(s / 2, s / 2); ctx.rotate(on ? t * 5 : 0); ctx.fillRect(-9, -2, 18, 4); ctx.fillRect(-2, -9, 4, 18); ctx.restore(); break; }
      case 2: { const f = 0.5 + 0.5 * Math.sin(t * 9 + b[0]); ctx.fillStyle = '#1c0a00'; ctx.fillRect(s / 2 - 16, 10, 32, 30); ctx.fillStyle = `rgba(251,146,60,${0.6 + 0.4 * f})`; ctx.fillRect(s / 2 - 13, 13, 26, 24); ctx.fillStyle = '#fef08a'; ctx.fillRect(s / 2 - 8, 18 + f * 3, 16, 10); break; }
      case 3: { ctx.fillRect(s / 2 - 12, s / 2 - 12, 24, 24); ctx.fillStyle = '#0f172a'; ctx.fillRect(s / 2 - 7, s / 2 - 7, 14, 14); ctx.fillStyle = col; for (let k = -1; k <= 1; k++) { ctx.fillRect(s / 2 + k * 8 - 1, s / 2 - 18, 2, 5); ctx.fillRect(s / 2 + k * 8 - 1, s / 2 + 13, 2, 5); } break; }
      case 4: { ctx.fillRect(10, s / 2 - 9, s - 20, 6); ctx.fillRect(10, s / 2 + 3, s - 20, 6); ctx.fillRect(s / 2 - 4, 8, 8, s - 16); break; }
      case 5: { for (let k = 0; k < 3; k++) { ctx.fillRect(14 + k * 12, s / 2 - 12, 7, 24); } break; }
      case 6: { ctx.beginPath(); ctx.arc(s / 2, s / 2, 22, 0, 6.283); ctx.lineWidth = 6; ctx.stroke(); ctx.fillRect(s / 2 - 26, s / 2 - 3, 52, 6); ctx.fillRect(s / 2 - 3, s / 2 - 26, 6, 52); break; }
      case 7: { ctx.beginPath(); ctx.moveTo(s / 2, 8); ctx.lineTo(s / 2 + 18, s - 10); ctx.lineTo(s / 2 - 18, s - 10); ctx.closePath(); ctx.globalAlpha = 0.35; ctx.fill(); ctx.globalAlpha = 1; ctx.stroke(); break; }
      case 8: { ctx.beginPath(); ctx.moveTo(s / 2 + 6, 8); ctx.lineTo(s / 2 - 10, s / 2 + 2); ctx.lineTo(s / 2 - 1, s / 2 + 2); ctx.lineTo(s / 2 - 6, s - 8); ctx.lineTo(s / 2 + 10, s / 2 - 4); ctx.lineTo(s / 2 + 1, s / 2 - 4); ctx.closePath(); ctx.fill(); break; }
      case 9: case 10: { const p = 0.5 + 0.5 * Math.sin(t * 3 + b[0]); ctx.globalAlpha = 0.5 + 0.5 * p; ctx.beginPath(); ctx.arc(s / 2, s / 2, kind === 10 ? 30 : 22, 0, 6.283); ctx.fill(); ctx.globalAlpha = 1; ctx.fillStyle = '#fff'; ctx.beginPath(); ctx.arc(s / 2, s / 2, 8 + p * 3, 0, 6.283); ctx.fill(); break; }
      case 11: case 12: case 13: { ctx.beginPath(); ctx.moveTo(s / 2, 4); ctx.lineTo(s - 4, s / 2); ctx.lineTo(s / 2, s - 4); ctx.lineTo(4, s / 2); ctx.closePath(); ctx.fill(); break; }
      case 14: { ctx.beginPath(); ctx.arc(s / 2, s / 2, on ? 8 : 5, 0, 6.283); ctx.fill(); if (on) { ctx.globalAlpha = 0.3; ctx.beginPath(); ctx.arc(s / 2, s / 2, 14, 0, 6.283); ctx.fill(); ctx.globalAlpha = 1; } break; }
      case 15: { ctx.beginPath(); ctx.arc(s / 2, s / 2, 8, 0, 6.283); ctx.fill(); const a = b[5] * Math.PI / 4; ctx.lineWidth = 5; ctx.beginPath(); ctx.moveTo(s / 2, s / 2); ctx.lineTo(s / 2 + Math.cos(a) * 14, s / 2 + Math.sin(a) * 14); ctx.stroke(); break; }
      case 16: case 17: { ctx.beginPath(); ctx.arc(s / 2, s / 2, 15, 0, 6.283); ctx.fill(); ctx.fillStyle = '#e7e5e4'; ctx.fillRect(s / 2, s / 2 - 4, 26, 8); ctx.fillStyle = col; ctx.beginPath(); ctx.arc(s / 2, s / 2, 6, 0, 6.283); ctx.fill(); break; }
      case 18: { ctx.fillStyle = '#a8a29e'; ctx.fillRect(3, 3, s - 6, s - 6); ctx.strokeStyle = '#292524'; ctx.lineWidth = 3; ctx.beginPath(); ctx.moveTo(5, 5); ctx.lineTo(s - 5, s - 5); ctx.moveTo(s - 5, 5); ctx.lineTo(5, s - 5); ctx.stroke(); break; }
      case 19: { for (let a = 0; a < 2; a++) for (let c = 0; c < 2; c++) { ctx.globalAlpha = 0.75; ctx.fillRect(8 + a * (s / 2 - 8), 8 + c * (s / 2 - 8), s / 2 - 12, s / 2 - 12); } ctx.globalAlpha = 1; break; }
      case 20: { ctx.fillRect(s / 2 - 12, s / 2 - 16, 24, 32); ctx.fillRect(s / 2 - 5, s / 2 - 21, 10, 5); ctx.fillStyle = '#0f172a'; ctx.fillRect(s / 2 - 8, s / 2 - 4, 16, 16); break; }
      case 21: { const p = 0.5 + 0.5 * Math.sin(t * 8); ctx.strokeStyle = '#ef4444'; ctx.lineWidth = 4; ctx.beginPath(); ctx.arc(s / 2, s / 2, 6 + p * 6, 0, 6.283); ctx.stroke(); ctx.fillStyle = '#fecaca'; ctx.beginPath(); ctx.arc(s / 2, s / 2, 3, 0, 6.283); ctx.fill(); break; }
      case 22: { ctx.fillStyle = '#4d7c0f'; ctx.beginPath(); ctx.ellipse(s / 2, s / 2, 22, 16, 0, 0, 6.283); ctx.fill(); ctx.fillStyle = '#1a2e05'; for (let k = 0; k < 4; k++) { ctx.beginPath(); ctx.arc(s / 2 - 14 + k * 9, s / 2 + (k % 2 ? 5 : -5), 4, 0, 6.283); ctx.fill(); } break; }
    }
    // полоса команды и прогресс
    ctx.fillStyle = team === 0 ? '#38bdf8' : team === 1 ? '#ef4444' : '#84cc16'; ctx.fillRect(0, -3, s, 3);
    if (b[10] > 0 && b[10] < 1 && kind !== 0) { ctx.fillStyle = '#0c0a09'; ctx.fillRect(3, s - 8, s - 6, 5); ctx.fillStyle = '#fde047'; ctx.fillRect(3, s - 8, (s - 6) * b[10], 5); }
    if ((kind === 16 || kind === 17) && b[11] >= 0) { ctx.fillStyle = '#0c0a09'; ctx.fillRect(3, s - 8, s - 6, 5); ctx.fillStyle = b[11] > 0 ? '#ef4444' : '#450a0a'; ctx.fillRect(3, s - 8, (s - 6) * Math.min(1, b[11] / (kind === 17 ? 40 : 30)), 5); }
    ctx.restore();
    if (b[6] < b[7]) { const w = s - 8; ctx.fillStyle = 'rgba(0,0,0,0.7)'; ctx.fillRect(cx - w / 2, y - 10, w, 5); const q = b[6] / b[7]; ctx.fillStyle = q > 0.5 ? '#4ade80' : q > 0.25 ? '#fbbf24' : '#ef4444'; ctx.fillRect(cx - w / 2, y - 10, w * q, 5); }
    ctx.font = 'bold 12px sans-serif'; ctx.textAlign = 'center';
    if (b[8] <= 0.3 && kind !== 18 && kind !== 19 && kind !== 11 && kind !== 12 && kind !== 0 && kind !== 21 && kind !== 22) { ctx.fillStyle = Math.sin(t * 6) > 0 ? '#fbbf24' : '#78350a'; ctx.fillText('⚡', cx, y - 14); }
    if ((kind === 16 || kind === 17) && b[11] <= 0) { ctx.fillStyle = Math.sin(t * 6 + 1) > 0 ? '#ef4444' : '#7f1d1d'; ctx.fillText('✖ патроны', cx, y - 26); }
    if (kind === 6 && b[15].length && team === 0) { ctx.fillStyle = '#bbf7d0'; ctx.fillText(`очередь: ${b[15].length}`, cx, y + s + 14); }
  }

  private drawUnit(ctx: CanvasRenderingContext2D, u: any, p: { x: number; y: number; ang: number }, t: number, sel: boolean) {
    const kind = u[1], team = u[2], flags = u[10]; const x = p.x, y = p.y;
    const body = team === 0 ? '#4d7c0f' : team === 1 ? '#991b1b' : '#3f6212';
    const light = team === 0 ? '#a3e635' : team === 1 ? '#f87171' : '#bef264';
    ctx.save(); ctx.translate(x, y);
    if (flags & 1) { ctx.save(); ctx.rotate(p.ang); ctx.fillStyle = team === 0 ? 'rgba(254,240,138,0.10)' : 'rgba(252,165,165,0.10)'; ctx.beginPath(); ctx.moveTo(0, 0); ctx.arc(0, 0, 130, -0.6, 0.6); ctx.closePath(); ctx.fill(); ctx.restore(); }
    ctx.fillStyle = 'rgba(0,0,0,0.35)'; ctx.beginPath(); ctx.ellipse(2, 4, kind === 2 || kind === 3 ? 16 : 10, kind === 2 || kind === 3 ? 11 : 7, 0, 0, 6.283); ctx.fill();
    ctx.rotate(p.ang);
    if (kind === 0) { ctx.fillStyle = '#f59e0b'; ctx.fillRect(-8, -7, 16, 14); ctx.fillStyle = '#292524'; ctx.beginPath(); ctx.moveTo(8, -5); ctx.lineTo(15, 0); ctx.lineTo(8, 5); ctx.fill(); if (u[12] !== 0 || u[13] !== 0) { ctx.fillStyle = '#fde68a'; ctx.fillRect(12, -2, 4, 4); } }
    else if (kind === 1) { ctx.fillStyle = '#1c1917'; ctx.fillRect(-10, -7, 20, 4); ctx.fillRect(-10, 3, 20, 4); ctx.fillStyle = body; ctx.fillRect(-10, -4, 20, 8); ctx.fillStyle = '#7dd3fc'; ctx.fillRect(3, -3, 5, 6); }
    else if (kind === 2) { ctx.fillStyle = '#1c1917'; ctx.fillRect(-14, -11, 28, 6); ctx.fillRect(-14, 5, 28, 6); ctx.fillStyle = body; ctx.fillRect(-14, -6, 28, 12); ctx.fillStyle = light; ctx.fillRect(-14, -6, 28, 3); ctx.fillStyle = '#0c0a09'; ctx.fillRect(0, -2, 20, 4); ctx.fillStyle = body; ctx.beginPath(); ctx.arc(0, 0, 7, 0, 6.283); ctx.fill(); }
    else if (kind === 3) { ctx.strokeStyle = '#1c1917'; ctx.lineWidth = 5; ctx.beginPath(); ctx.moveTo(-8, -8); ctx.lineTo(-14, -16); ctx.moveTo(-8, 8); ctx.lineTo(-14, 16); ctx.moveTo(8, -8); ctx.lineTo(14, -16); ctx.moveTo(8, 8); ctx.lineTo(14, 16); ctx.stroke(); ctx.fillStyle = body; ctx.beginPath(); for (let k = 0; k < 8; k++) { const a = k * 0.785 + 0.39; ctx.lineTo(Math.cos(a) * 14, Math.sin(a) * 14); } ctx.closePath(); ctx.fill(); ctx.fillStyle = '#0c0a09'; ctx.fillRect(0, -3, 24, 6); ctx.fillStyle = light; ctx.beginPath(); ctx.arc(0, 0, 6, 0, 6.283); ctx.fill(); }
    else if (kind === 4) { ctx.fillStyle = '#44403c'; ctx.beginPath(); ctx.moveTo(13, 0); ctx.lineTo(-9, -8); ctx.lineTo(-5, 0); ctx.lineTo(-9, 8); ctx.closePath(); ctx.fill(); ctx.fillStyle = Math.sin(t * 8 + u[0]) > 0.4 ? '#ef4444' : '#7f1d1d'; ctx.fillRect(-3, -2, 4, 4); }
    else { ctx.fillStyle = '#3f6212'; ctx.beginPath(); for (let k = 0; k < 10; k++) { const a = k * 0.628, r = k % 2 ? 6 : 12; ctx.lineTo(Math.cos(a) * r, Math.sin(a) * r); } ctx.closePath(); ctx.fill(); ctx.fillStyle = '#ef4444'; ctx.fillRect(3, -2, 4, 4); }
    ctx.restore();
    const w = kind === 2 || kind === 3 ? 28 : 22;
    if (u[6] < u[7] || sel) { ctx.fillStyle = 'rgba(0,0,0,0.7)'; ctx.fillRect(x - w / 2, y - 22, w, 4); const q = u[6] / u[7]; ctx.fillStyle = q > 0.5 ? '#4ade80' : q > 0.25 ? '#fbbf24' : '#ef4444'; ctx.fillRect(x - w / 2, y - 22, w * q, 4); }
    ctx.font = 'bold 10px sans-serif'; ctx.textAlign = 'center';
    if (kind >= 1 && kind <= 4 && u[8] <= 0) { ctx.fillStyle = Math.sin(t * 6) > 0 ? '#ef4444' : '#7f1d1d'; ctx.fillText('✖ патроны', x, y - 26); }
    else if (kind >= 1 && kind <= 4 && u[9] <= 0) { ctx.fillStyle = '#facc15'; ctx.fillText('⛽', x, y - 26); }
    else if (flags & 8 && kind !== 4 && kind !== 5) { ctx.fillStyle = 'rgba(148,163,184,0.8)'; ctx.fillText('тьма', x, y - 26); }
    if (kind === 4 && team === 1) { ctx.strokeStyle = 'rgba(252,165,165,0.35)'; ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.arc(x, y, 14, 0, 6.283); ctx.stroke(); ctx.setLineDash([]); }
  }

  drawMinimap(ctx: CanvasRenderingContext2D, size: number, map: Uint8Array | null, snap: any, cam: { x: number; y: number; zoom: number }, vw: number, vh: number) {
    ctx.fillStyle = '#030407'; ctx.fillRect(0, 0, size, size);
    if (!map || !snap) return;
    const N = W * H, k = size / W;
    const img = ctx.createImageData(W, H); const d = img.data;
    const rock = map.subarray(0, N), ore = map.subarray(N, 2 * N), ex = map.subarray(2 * N, 3 * N), li = map.subarray(3 * N, 4 * N);
    for (let i = 0; i < N; i++) {
      if (!ex[i]) continue; const o = i * 4; const L = li[i] / 255; const r = rock[i];
      if (r === 0) { if (ore[i] === 6) { d[o] = 249; d[o + 1] = 115; d[o + 2] = 22; } else { d[o] = 60 + 120 * L; d[o + 1] = 52 + 90 * L; d[o + 2] = 44 + 50 * L; } }
      else { const c = r === 1 ? 70 : r === 2 ? 92 : 38; d[o] = c; d[o + 1] = c + (ore[i] ? 20 : 0); d[o + 2] = c + (ore[i] ? 40 : 0); }
      d[o + 3] = 255;
    }
    const tmp = this.mini || (this.mini = document.createElement('canvas')); tmp.width = W; tmp.height = H;
    tmp.getContext('2d')!.putImageData(img, 0, 0);
    ctx.imageSmoothingEnabled = false; ctx.drawImage(tmp, 0, 0, size, size);
    for (const b of snap.blds) { ctx.fillStyle = b[2] === 0 ? '#38bdf8' : b[2] === 1 ? '#ef4444' : '#84cc16'; ctx.fillRect(b[3] * k, b[4] * k, Math.max(2, this.sizeOf(b[1]) * k), Math.max(2, this.sizeOf(b[1]) * k)); }
    for (const u of snap.units) { ctx.fillStyle = u[2] === 0 ? '#bef264' : u[2] === 1 ? '#fecaca' : '#fde047'; ctx.fillRect(u[3] * k - 1, u[4] * k - 1, 2.5, 2.5); }
    ctx.strokeStyle = 'rgba(255,255,255,0.85)'; ctx.lineWidth = 1; ctx.strokeRect((cam.x / T) * k, (cam.y / T) * k, (vw / cam.zoom / T) * k, (vh / cam.zoom / T) * k);
  }
  private mini: HTMLCanvasElement | null = null;
}
