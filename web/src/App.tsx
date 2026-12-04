import { useCallback, useEffect, useRef, useState } from 'react';
import {
  Pickaxe, Route, Zap, Cpu, Layers, Pause, Play, RotateCcw, Home, HelpCircle, Trophy, Skull, Eye, Crosshair,
  FlaskConical, Gauge, Trash2, X, FastForward, Users, Wrench, AlertTriangle, ZoomIn, ZoomOut,
  Hammer, Factory, Shield, Package,
} from 'lucide-react';
import { Game, type UiState } from './dvl/game';
import { BCOL, ICOL } from './dvl/render';

interface Score { name: string; score: number; win: boolean; time: number; diff: number; date: number }
const SK = 'dvl_scores_v1';
const loadScores = (): Score[] => { try { return JSON.parse(localStorage.getItem(SK) || '[]'); } catch { return []; } };
const fmt = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
const PHASES = ['Проходка', 'Разведка глубин', 'Война в тенях', 'Штурм Ядра'];
const DIFFS = [{ n: 'Рекрут', d: 'Враг медлит и бьёт реже' }, { n: 'Ветеран', d: 'Честная война по документу' }, { n: 'Генерал', d: 'Первый удар на 4-й минуте' }];
const STOCK = [5, 7, 6, 8, 9, 10, 1, 3, 4, 11, 12];
const toastKind = (t: string) => /Потеряно|Прорыв|перерезана|выслал|Гнездо|Перегорел|ударн/.test(t) ? 'bad' : /Обнаружено|Исследовано|готов|развёрнута|сохранена|проложена|уничтожен/.test(t) ? 'good' : /нужно|Нет|нельзя|Не хватает|Максимум|Очередь/i.test(t) ? 'warn' : 'info';

export default function App() {
  const [screen, setScreen] = useState<'menu' | 'game'>('menu');
  const [diff, setDiff] = useState(1);
  const [ui, setUi] = useState<UiState | null>(null);
  const [toasts, setToasts] = useState<{ id: number; text: string; kind: string }[]>([]);
  const [scores, setScores] = useState<Score[]>(loadScores);
  const [name, setName] = useState('Командир');
  const [saved, setSaved] = useState(false);
  const [over, setOver] = useState<{ o: number; s: any } | null>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const miniRef = useRef<HTMLCanvasElement>(null);
  const gameRef = useRef<Game | null>(null);
  const idRef = useRef(1);

  const toast = useCallback((text: string) => {
    const id = idRef.current++;
    setToasts((p) => [...p.slice(-4), { id, text, kind: toastKind(text) }]);
    setTimeout(() => setToasts((p) => p.filter((t) => t.id !== id)), 4200);
  }, []);

  useEffect(() => {
    if (screen !== 'game' || !canvasRef.current) return;
    const g = new Game(canvasRef.current, setUi, toast, (o, s) => { setOver({ o, s }); setSaved(false); });
    gameRef.current = g;
    void g.start(diff).then(() => g.setMinimap(miniRef.current));
    return () => { g.stop(); gameRef.current = null; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [screen]);

  const g = () => gameRef.current;
  const start = (d: number) => { setDiff(d); setOver(null); setUi(null); setToasts([]); setScreen('game'); };
  const toMenu = () => { setScreen('menu'); setOver(null); setUi(null); setScores(loadScores()); };
  const save = () => {
    if (!over || saved) return;
    const list = [...loadScores(), { name: name.trim() || 'Командир', score: over.s.score, win: over.o === 1, time: over.s.time, diff, date: Date.now() }].sort((a, b) => b.score - a.score).slice(0, 10);
    try { localStorage.setItem(SK, JSON.stringify(list)); } catch { /* noop */ }
    setScores(list); setSaved(true);
  };

  if (screen === 'menu') return <Menu diff={diff} setDiff={setDiff} scores={scores} onStart={() => start(diff)} />;
  const s = ui?.snap;
  return (
    <div className="relative h-screen w-screen overflow-hidden bg-[#030407] text-zinc-100 select-none">
      <canvas ref={canvasRef} className="block h-full w-full" style={{ cursor: ui?.mode === 'build' ? 'copy' : ui?.mode === 'drill' ? 'crosshair' : 'default' }} />
      {s && ui && (
        <>
          <TopBar s={s} ui={ui} g={g} />
          <div className="pointer-events-none absolute left-1/2 top-12 z-20 flex w-full max-w-lg -translate-x-1/2 flex-col items-center gap-1 px-3">
            {toasts.map((t) => (
              <div key={t.id} className={`toast-in rounded-lg border px-3 py-1 text-xs font-medium shadow-xl backdrop-blur-md sm:text-sm ${
                t.kind === 'bad' ? 'border-red-500/50 bg-red-950/85 text-red-100' : t.kind === 'good' ? 'border-emerald-500/50 bg-emerald-950/85 text-emerald-100'
                : t.kind === 'warn' ? 'border-amber-500/50 bg-amber-950/85 text-amber-100' : 'border-sky-500/40 bg-sky-950/80 text-sky-100'}`}>{t.text}</div>
            ))}
          </div>
          {s.power.siph > 0 && <div className="absolute left-2 top-12 z-10 flex animate-pulse items-center gap-1.5 rounded-lg border border-red-500/60 bg-red-950/90 px-2.5 py-1 text-xs font-bold text-red-200"><AlertTriangle size={13} /> УТЕЧКА ЭНЕРГИИ −{Math.round(s.power.siph)} кВт: ищите врезку вдоль ЛЭП</div>}
          {s.power.dem > s.power.gen && <div className="absolute left-2 top-20 z-10 flex items-center gap-1.5 rounded-lg border border-amber-400/60 bg-amber-950/90 px-2.5 py-1 text-xs font-bold text-amber-200"><Zap size={13} /> Блэкаут: {Math.round(s.power.gen)}/{Math.round(s.power.dem)} кВт</div>}
          <div className="absolute bottom-[110px] left-2 z-10 max-w-[250px] rounded-xl border border-amber-500/25 bg-black/75 px-2.5 py-1.5 text-[10px] leading-snug text-amber-100/90 backdrop-blur-md sm:bottom-[118px] sm:max-w-[330px] sm:px-3 sm:py-2 sm:text-[11px]">
            <b className="text-amber-300">Задача: </b>{g()?.hint()}
          </div>
          <div className="absolute bottom-[158px] left-2 z-10 flex gap-1.5 sm:hidden">
            <button className="rounded-lg border border-emerald-500/40 bg-emerald-950/80 px-2.5 py-1.5 text-[11px] font-bold text-emerald-200 backdrop-blur active:scale-95" onClick={() => g()?.selectAllArmy()}>Армия</button>
            <button className="rounded-lg border border-amber-500/40 bg-amber-950/80 px-2.5 py-1.5 text-[11px] font-bold text-amber-200 backdrop-blur active:scale-95" onClick={() => g()?.selectDroids()}>Дроиды</button>
            <button className="rounded-lg border border-sky-500/40 bg-sky-950/80 px-2.5 py-1.5 text-[11px] font-bold text-sky-200 backdrop-blur active:scale-95" onClick={() => g()?.selectCore()}>Ядро</button>
          </div>
          <Selection s={s} ui={ui} g={g} defs={ui.defs} />
          <div className="absolute right-2 top-12 z-10 overflow-hidden rounded-lg border border-amber-500/30 bg-black/75 shadow-xl">
            <canvas ref={miniRef} width={168} height={168} className="block h-[112px] w-[112px] cursor-pointer sm:h-[168px] sm:w-[168px]"
              onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); g()?.centerOn(((e.clientX - r.left) / r.width) * 128 * 32, ((e.clientY - r.top) / r.height) * 128 * 32); }} />
            <div className="flex justify-between border-t border-white/10 px-1.5 py-1 text-[10px] text-zinc-400">
              <button className="hover:text-amber-300" onClick={() => g()?.centerCore()}>База [H]</button>
              <span className="flex gap-1"><button onClick={() => g()?.zoomBy(1.25)}><ZoomIn size={12} /></button><button onClick={() => g()?.zoomBy(0.8)}><ZoomOut size={12} /></button></span>
            </div>
          </div>
          <Bottom s={s} ui={ui} g={g} />
          {ui.techOpen && <TechModal s={s} defs={ui.defs} g={g} onClose={() => { if (g()) { g()!.techOpen = false; } }} />}
          {ui.schemOpen && <SchemModal s={s} g={g} onClose={() => { if (g()) g()!.schemOpen = false; }} />}
          {ui.helpOpen && <Help onClose={() => { if (g()) g()!.helpOpen = false; }} />}
          {ui.paused && !over && (
            <div className="absolute left-1/2 top-1/3 z-30 flex -translate-x-1/2 flex-col items-center gap-2 rounded-2xl border border-amber-500/40 bg-zinc-900/90 px-6 py-4 text-center shadow-2xl backdrop-blur-md">
              <div className="flex items-center gap-2 text-xl font-black text-amber-300"><Pause size={22} /> ПАУЗА</div>
              <p className="text-[11px] text-zinc-400">Симуляция остановлена — строить и отдавать приказы можно.</p>
              <div className="flex gap-2 text-xs font-semibold">
                <button className="rounded-xl bg-amber-500 px-3 py-1.5 text-black hover:bg-amber-400" onClick={() => g()?.togglePause()}>Продолжить [Space]</button>
                <button className="rounded-xl border border-white/15 bg-white/5 px-3 py-1.5 hover:bg-white/10" onClick={() => { setOver(null); g()?.restart(); }}>Заново</button>
                <button className="rounded-xl border border-white/15 bg-white/5 px-3 py-1.5 text-zinc-400 hover:bg-white/10" onClick={toMenu}>В меню</button>
              </div>
            </div>
          )}
          {over && <GameOver over={over} diff={diff} name={name} setName={setName} saved={saved} onSave={save} onRestart={() => { setOver(null); g()?.restart(); }} onMenu={toMenu} scores={scores} />}
        </>
      )}
      {!s && <div className="absolute inset-0 flex items-center justify-center text-sm text-zinc-400">Запуск подземелья…</div>}
    </div>
  );
}

function TopBar({ s, ui, g }: { s: any; ui: UiState; g: () => Game | null }) {
  const d = ui.defs;
  return (
    <div className="absolute left-0 right-0 top-0 z-10 flex items-center gap-2 overflow-x-auto border-b border-amber-500/20 bg-gradient-to-r from-zinc-950/95 via-[#140f0c]/95 to-zinc-950/95 px-2 py-1.5 text-xs backdrop-blur-md">
      <span className="hidden shrink-0 items-center gap-1 font-black tracking-tight text-amber-300 sm:flex"><Pickaxe size={14} /> DEEP VEIN</span>
      <div className="flex shrink-0 items-center gap-1.5">
        {STOCK.map((i) => (s.stock[i] > 0 || [5, 9, 10].includes(i)) && (
          <span key={i} className="flex items-center gap-1 rounded bg-white/5 px-1.5 py-0.5 font-mono font-bold" title={d.items[i]}>
            <i className="inline-block h-2.5 w-2.5 rounded-sm" style={{ background: ICOL[i] }} />{s.stock[i]}
          </span>
        ))}
      </div>
      <span className={`flex shrink-0 items-center gap-1 rounded px-1.5 py-0.5 font-mono font-bold ${s.power.dem > s.power.gen ? 'animate-pulse bg-red-500/20 text-red-300' : 'bg-white/5 text-cyan-300'}`} title="Энергосеть: выработка / потребление">
        <Zap size={12} /> {Math.round(s.power.gen)}/{Math.round(s.power.dem)} кВт
      </span>
      <span className="hidden shrink-0 items-center gap-1 rounded bg-white/5 px-1.5 py-0.5 text-lime-300 sm:flex" title="Буровые дроиды"><Wrench size={12} /> {s.droids}</span>
      <span className="hidden shrink-0 items-center gap-1 rounded bg-white/5 px-1.5 py-0.5 text-emerald-300 sm:flex" title="Армия"><Users size={12} /> {s.army}</span>
      <span className="hidden shrink-0 rounded bg-amber-500/10 px-2 py-0.5 font-semibold text-amber-200 md:inline">{PHASES[s.phase]} · {fmt(s.time)}</span>
      <span className={`flex shrink-0 items-center gap-1 rounded px-1.5 py-0.5 ${s.enemy.known ? 'bg-red-500/15 text-red-300' : 'bg-white/5 text-zinc-500'}`}>
        <Eye size={11} /> {s.enemy.known ? `${Math.round(s.enemy.hp)}` : 'разведка'}
      </span>
      <span className="flex shrink-0 items-center gap-1 font-mono font-bold text-amber-300"><Trophy size={12} /> {s.score}</span>
      <span className="flex-1" />
      <button className={`rounded border p-1 ${ui.speed === 2 ? 'border-amber-400 bg-amber-500/20 text-amber-300' : 'border-white/10 bg-white/5'}`} onClick={() => g()?.setSpeed(ui.speed === 1 ? 2 : 1)} title="Скорость [F]"><FastForward size={13} /></button>
      <button className="rounded border border-white/10 bg-white/5 p-1 hover:bg-white/10" onClick={() => g()?.togglePause()} title="Пауза [Space]"><Pause size={13} /></button>
      <button className="rounded border border-white/10 bg-white/5 p-1 hover:bg-white/10" onClick={() => { const gg = g(); if (gg) { gg.helpOpen = true; gg.emitUi(); } }} title="Управление"><HelpCircle size={13} /></button>
    </div>
  );
}

const CATS = [
  { n: 'Бурение', ic: Hammer }, { n: 'Заводы', ic: Factory }, { n: 'Энергия', ic: Zap },
  { n: 'Оборона', ic: Shield }, { n: 'Склады', ic: Package }, { n: 'Наука', ic: FlaskConical },
];

function Bottom({ s, ui, g }: { s: any; ui: UiState; g: () => Game | null }) {
  const d = ui.defs;
  const [cat, setCat] = useState(1);
  const modes = [
    { id: 'drill', n: 'Бурение', k: 'B', ic: Pickaxe }, { id: 'logi', n: 'Линии', k: 'C', ic: Route },
    { id: 'tech', n: 'Технологии', k: 'T', ic: FlaskConical }, { id: 'schem', n: 'Схемы', k: 'E', ic: Layers },
  ] as const;
  useEffect(() => { if (ui.mode === 'build' && ui.buildKind >= 0) setCat(d.buildings[ui.buildKind].cat); }, [ui.buildKind]); // eslint-disable-line react-hooks/exhaustive-deps
  const items = d.buildings.filter((b: any) => b.buildable && b.cat === cat);
  return (
    <div className="absolute bottom-0 left-0 right-0 z-10 border-t border-amber-500/20 bg-gradient-to-r from-zinc-950/95 via-[#140f0c]/95 to-zinc-950/95 px-2 py-1.5 backdrop-blur-md">
      <div className="flex items-stretch gap-1.5">
        <div className="grid shrink-0 grid-cols-2 gap-1">
          {modes.map((m) => {
            const Ic = m.ic; const on = m.id === 'tech' ? ui.techOpen : m.id === 'schem' ? ui.schemOpen : ui.mode === m.id;
            return (
              <button key={m.id} onClick={() => { const gg = g(); if (!gg) return; if (m.id === 'tech') { gg.techOpen = !gg.techOpen; gg.schemOpen = false; } else if (m.id === 'schem') { gg.schemOpen = !gg.schemOpen; gg.techOpen = false; } else gg.setMode(m.id as any); gg.emitUi(); }}
                className={`flex min-h-[42px] w-[62px] flex-col items-center justify-center gap-0.5 rounded-lg border px-1 py-0.5 transition active:scale-95 ${on ? 'border-sky-400 bg-sky-500/25' : 'border-sky-500/25 bg-sky-950/30 hover:bg-sky-900/40'}`} title={`${m.n} [${m.k}]`}>
                <Ic size={14} className="text-sky-300" /><span className="text-[8px] font-bold leading-none">{m.n}</span><span className="font-mono text-[8px] leading-none text-sky-300/70">[{m.k}]</span>
              </button>
            );
          })}
        </div>
        <div className="w-px shrink-0 bg-white/10" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="flex gap-1 overflow-x-auto pb-0.5">
            {CATS.map((c, i) => {
              const Ic = c.ic; const on = cat === i;
              const n = d.buildings.filter((b: any) => b.buildable && b.cat === i).length;
              return (
                <button key={c.n} onClick={() => setCat(i)}
                  className={`flex shrink-0 items-center gap-1 rounded-md border px-2 py-1 text-[10px] font-bold transition active:scale-95 ${on ? 'border-amber-400 bg-amber-500/25 text-amber-200' : 'border-white/10 bg-white/5 text-zinc-300 hover:border-amber-500/40'}`}>
                  <Ic size={12} /><span>{c.n}</span><span className="font-mono text-[9px] opacity-60">{n}</span>
                </button>
              );
            })}
          </div>
          <div className="flex gap-1.5 overflow-x-auto pb-0.5">
            {items.map((b: any) => {
              const locked = b.tech && s.tech[b.tech[0]] < b.tech[1];
              const afford = b.cost.every((c: number[]) => s.stock[c[0]] >= c[1]);
              const on = ui.mode === 'build' && ui.buildKind === b.id;
              return (
                <button key={b.id} onClick={() => g()?.selectBuild(b.id)} title={`${b.name} [${b.key}] — ${b.desc}`}
                  className={`flex min-h-[54px] w-[66px] shrink-0 flex-col items-center justify-center gap-0.5 rounded-lg border px-1 py-1 transition active:scale-95 sm:w-[64px] ${on ? 'border-amber-400 bg-amber-500/25' : locked ? 'border-white/10 bg-white/5 opacity-40' : afford ? 'border-white/10 bg-white/5 hover:border-amber-500/40 hover:bg-white/10' : 'border-white/10 bg-white/5 opacity-60'}`}>
                  <span className="flex h-4 w-4 items-center justify-center rounded-sm text-[9px] font-black text-black" style={{ background: BCOL[b.id] }}>{b.key || '·'}</span>
                  <span className="w-full truncate text-center text-[9px] font-semibold leading-tight">{b.name.split(' ')[0]}</span>
                  <span className="flex gap-1 font-mono text-[9px] font-bold leading-none">{locked ? <span className="text-zinc-400">🔒 ур.{b.tech[1]}</span> : b.cost.map((c: number[]) => <span key={c[0]} style={{ color: afford ? ICOL[c[0]] : '#f87171' }}>{c[1]}</span>)}</span>
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}

function Selection({ s, ui, g, defs }: { s: any; ui: UiState; g: () => Game | null; defs: any }) {
  const b = ui.selBld ? s.blds.find((q: any) => q[0] === ui.selBld) : null;
  const units = s.units.filter((u: any) => u[2] === 0);
  const ln = ui.selLine ? s.lines.find((q: any) => q[0] === ui.selLine) : null;
  const box = 'absolute bottom-[110px] right-2 z-10 w-[230px] rounded-xl border border-white/15 bg-black/80 p-2.5 text-xs backdrop-blur-md sm:bottom-[118px] sm:w-[270px]';
  if (b) {
    const d = defs.buildings[b[1]]; const hp = Math.round((b[6] / b[7]) * 100);
    const buf = (arr: number[]) => { const o: string[] = []; for (let k = 0; k < arr.length; k += 2) o.push(`${defs.short[arr[k]]}:${arr[k + 1]}`); return o.join(' '); };
    const producers = b[1] === 6 ? [1, 2, 3, 4] : b[1] === 0 ? [0] : [];
    return (
      <div className={box}>
        <div className="flex items-center justify-between"><b className="text-sm" style={{ color: BCOL[b[1]] }}>{d.name}</b><span className="font-mono text-[10px] text-zinc-400">{hp}% · КПД {Math.round(b[8] * 100)}%</span></div>
        <p className="mt-0.5 text-[10px] text-zinc-400">{d.desc}</p>
        {b[1] !== 0 && b[13].length > 0 && <div className="mt-1 text-[10px] text-zinc-300">Вход: {buf(b[13])}</div>}
        {b[14].length > 0 && <div className="mt-0.5 text-[10px] text-emerald-300">Выход: {buf(b[14])}</div>}
        {(b[1] === 16 || b[1] === 17) && <div className={`mt-1 text-[10px] font-bold ${b[11] > 0 ? 'text-zinc-300' : 'text-red-400'}`}>Патроны: {Math.round(b[11])}</div>}
        {producers.length > 0 && (
          <div className="mt-1.5 grid grid-cols-2 gap-1">
            {producers.map((u) => {
              const ud = defs.units[u]; const locked = ud.tech && s.tech[ud.tech[0]] < ud.tech[1];
              const can = !locked && ud.cost.every((c: number[]) => (b[1] === 0 ? s.stock : b[13][b[13].indexOf(c[0]) + 1] || 0) >= c[1]);
              return (
                <button key={u} onClick={() => g()?.produce(u)} className={`rounded border px-1.5 py-1 text-left text-[10px] ${can ? 'border-emerald-500/40 bg-emerald-950/40 hover:bg-emerald-900/60' : 'border-white/10 bg-white/5 opacity-50'}`} title={ud.desc}>
                  <div className="font-bold">{locked ? `🔒 ${ud.name}` : ud.name}</div>
                  <div className="font-mono text-[9px] text-zinc-400">{ud.cost.map((c: number[]) => `${c[1]} ${defs.short[c[0]]}`).join(' · ')}</div>
                </button>
              );
            })}
          </div>
        )}
        {b[15].length > 0 && <div className="mt-1 text-[10px] text-lime-300">Очередь: {b[15].map((u: number) => defs.units[u].name.split(' ')[0]).join(', ')} {b[10] > 0 && `(${Math.round(b[10] * 100)}%)`}</div>}
        {b[1] === 7 && <div className="mt-1 text-[10px] text-purple-300">{s.research ? `Цель: ${defs.branches[s.research.b]}` : 'Выберите цель в Технологиях [T]'}</div>}
      </div>
    );
  }
  if (ln) {
    const sb = s.blds.find((q: any) => q[0] === ln[7]); const db = s.blds.find((q: any) => q[0] === ln[8]);
    const sn = sb ? defs.buildings[sb[1]].name : '?'; const dn = db ? defs.buildings[db[1]].name : '?';
    const cargo: Record<number, number> = {}; for (const it of ln[6]) cargo[it[0]] = (cargo[it[0]] || 0) + 1;
    return (
      <div className={box}>
        <div className="flex items-center justify-between"><b className="text-sm text-sky-300">Конвейер T{ln[2]}</b><span className="font-mono text-[10px] text-zinc-400">HP {Math.round(ln[3])}</span></div>
        <p className="mt-0.5 text-[11px] text-zinc-300">{sn} → {dn}</p>
        <div className="mt-0.5 text-[10px] text-zinc-400">В пути: {ln[6].length ? Object.entries(cargo).map(([k, n]) => `${defs.short[+k]}:${n}`).join(' ') : 'пусто'}</div>
        <button className="mt-1.5 flex w-full items-center justify-center gap-1.5 rounded-lg border border-red-500/50 bg-red-950/50 py-1.5 text-[11px] font-bold text-red-200 hover:bg-red-900/60" onClick={() => g()?.deleteSelection()}><Trash2 size={12} /> Снести линию [Del]</button>
      </div>
    );
  }
  if (ui.selUnits > 0) {
    const sel = units.filter((u: any) => ui.selUnits > 0 && g()?.selUnits.has(u[0]));
    const droid = sel.some((u: any) => u[1] === 0); const lights = sel.some((u: any) => u[10] & 1);
    return (
      <div className={box}>
        <div className="flex items-center justify-between"><b className="text-sm text-lime-300">Выбрано: {ui.selUnits}</b><button className="text-[10px] text-zinc-400 hover:text-white" onClick={() => g()?.selectAllArmy()}>вся армия</button></div>
        {sel.slice(0, 4).map((u: any) => <div key={u[0]} className="mt-0.5 flex justify-between text-[10px] text-zinc-300"><span>{defs.units[u[1]].name}</span><span className="font-mono">{Math.round((u[6] / u[7]) * 100)}% · патроны {Math.round(u[8])}</span></div>)}
        <div className="mt-1.5 grid grid-cols-3 gap-1 text-[10px] font-semibold">
          <button className="rounded border border-white/15 bg-white/5 py-1 hover:bg-white/10" onClick={() => g()?.stopUnits()}>Стоп [X]</button>
          <button className={`rounded border py-1 ${lights ? 'border-amber-400/50 bg-amber-500/20 text-amber-200' : 'border-white/15 bg-white/5'}`} onClick={() => g()?.toggleLights()} title="Фары: без света юниты невидимы для турелей, но вдвое медленнее">Фары [L]</button>
          {droid ? <button className="rounded border border-orange-400/50 bg-orange-500/20 py-1 text-orange-200" onClick={() => g()?.orderDig()}>Копать</button> : <button className="rounded border border-white/15 bg-white/5 py-1" onClick={() => g()?.selectDroids()}>Дроиды</button>}
        </div>
        <p className="mt-1 text-[9px] text-zinc-500">ПКМ — атака/движение (Shift — только идти). Кроты: ПКМ по ЛЭП врага — вампир, по линии — мина.</p>
      </div>
    );
  }
  if (ui.logiSrc > 0) return <div className={box}><b className="text-sky-300">Логистика: источников {ui.logiSrc}</b><p className="mt-1 text-[10px] text-zinc-300">Кликните по зданию-приёмнику — линия проложится сама. Рамкой можно выбрать несколько источников.</p></div>;
  return null;
}

function TechModal({ s, defs, g, onClose }: { s: any; defs: any; g: () => Game | null; onClose: () => void }) {
  return (
    <div className="absolute inset-0 z-30 flex items-center justify-center bg-black/70 p-3 backdrop-blur-sm" onClick={onClose}>
      <div className="max-h-[92vh] w-full max-w-full overflow-y-auto rounded-2xl border border-purple-500/30 bg-zinc-900/95 p-3 sm:max-w-3xl sm:p-4" onClick={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between"><h3 className="flex items-center gap-2 text-base font-black text-purple-300"><FlaskConical size={18} /> ДРЕВО ТЕХНОЛОГИЙ</h3><button onClick={onClose} className="rounded bg-white/5 p-1 hover:bg-white/10"><X size={15} /></button></div>
        <p className="mt-1 text-[11px] text-zinc-400">Терминал поглощает ресурсы только с конвейерных линий. Подведите линии от производства или раздачи Ядра.</p>
        {s.research && (
          <div className="mt-2 rounded-lg border border-purple-500/30 bg-purple-950/30 p-2 text-xs">
            <b>Идёт исследование:</b> {defs.branches[s.research.b]} · ур. {s.research.lvl + 1}
            <div className="mt-1 flex flex-wrap gap-2">{s.research.need.map((n: number[], k: number) => <span key={k} className="rounded bg-white/10 px-1.5 py-0.5 font-mono text-[11px]">{defs.items[n[0]]}: {n[1]}/{n[2]}</span>)}</div>
            {!s.research.term && <div className="mt-1 text-[11px] text-amber-300">Нет исследовательского терминала [9]!</div>}
          </div>
        )}
        <div className="mt-3 grid gap-3 md:grid-cols-3">
          {defs.tech.map((br: any[], b: number) => (
            <div key={b} className="rounded-xl border border-white/10 bg-white/[0.03] p-2">
              <div className="text-xs font-black text-amber-300">{defs.branches[b]}</div>
              {br.map((lv: any, l: number) => {
                const have = s.tech[b] >= l + 1; const next = s.tech[b] === l;
                return (
                  <div key={l} className={`mt-1.5 rounded-lg border p-2 text-[11px] ${have ? 'border-emerald-500/40 bg-emerald-950/30' : next ? 'border-amber-400/60 bg-amber-950/20' : 'border-white/10 bg-white/5 opacity-55'}`}>
                    <div className="flex justify-between font-bold"><span>Ур. {l + 1} · {lv.name}</span>{have && <span className="text-emerald-400">✓</span>}</div>
                    <div className="text-[10px] text-zinc-400">{lv.desc}</div>
                    {!have && l > 0 && <div className="mt-1 font-mono text-[10px] text-amber-200">{lv.req.map((r: number[]) => `${defs.items[r[0]]} ${s.stock[r[0]]}/${r[1]}`).join(' · ')}</div>}
                    {next && <button className="mt-1 w-full rounded bg-purple-500/80 py-1 text-[10px] font-bold text-white hover:bg-purple-400" onClick={() => g()?.research(b)}>{s.research?.b === b ? 'Исследуется…' : 'Исследовать'}</button>}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function SchemModal({ s, g, onClose }: { s: any; g: () => Game | null; onClose: () => void }) {
  return (
    <div className="absolute inset-0 z-30 flex items-center justify-center bg-black/70 p-3 backdrop-blur-sm" onClick={onClose}>
      <div className="max-h-[92vh] w-full max-w-full overflow-y-auto rounded-2xl border border-sky-500/30 bg-zinc-900/95 p-3 sm:max-w-lg sm:p-4" onClick={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between"><h3 className="flex items-center gap-2 text-base font-black text-sky-300"><Layers size={18} /> СХЕМЫ (Blueprints)</h3><button onClick={onClose} className="rounded bg-white/5 p-1 hover:bg-white/10"><X size={15} /></button></div>
        <p className="mt-1 text-[11px] text-zinc-400">Обведите свои постройки рамкой — схема запомнит здания, направления и линии. Развёртывание одним кликом.</p>
        <button className="mt-2 w-full rounded-xl border border-sky-400/50 bg-sky-500/20 py-2 text-xs font-bold text-sky-200 hover:bg-sky-500/30" onClick={() => { g()?.setMode('schem'); }}>＋ Сохранить схему с экрана [G]</button>
        <div className="mt-2 grid gap-2 sm:grid-cols-2">
          {s.schems.map((sc: any, i: number) => (
            <div key={i} className="rounded-xl border border-white/10 bg-white/5 p-2 text-xs">
              <div className="flex justify-between font-bold"><span>{sc.name}</span><span className="font-mono text-[10px] text-zinc-400">{sc.w}×{sc.h}</span></div>
              <div className="text-[10px] text-zinc-400">{sc.items.length} построек · {sc.links.length} линий</div>
              <div className="mt-1 flex gap-1">
                <button className="flex-1 rounded bg-sky-500/80 py-1 text-[10px] font-bold hover:bg-sky-400" onClick={() => g()?.schemPlace(i)}>Развернуть</button>
                <button className="rounded bg-white/10 px-2 hover:bg-red-500/30" onClick={() => g()?.schemDelete(i)}><Trash2 size={11} /></button>
              </div>
            </div>
          ))}
          {s.schems.length === 0 && <div className="text-[11px] text-zinc-500">Пока нет схем.</div>}
        </div>
      </div>
    </div>
  );
}

function Help({ onClose }: { onClose: () => void }) {
  const rows = [
    ['WASD / стрелки / край экрана', 'камера'], ['Колесо', 'зум'], ['B + ЛКМ (тянуть)', 'бурение породы'], ['C', 'логистика: рамка источников → клик по приёмнику'],
    ['V', 'опора ЛЭП (зелёная линия — пролёт допустим)'], ['ЛКМ по своей линии / Del', 'выбрать линию / снести линию или здание'],
    ['ПКМ', 'отмена / приказ / снос своего здания или линии'], ['T / Q / E', 'технологии / пипетка / схемы'],
    ['1–0, Z, X, J, K, U, O, P, I, Y, N', 'постройки'], ['R', 'поворот прожектора'], ['L', 'фары выбранных'], ['X', 'стоп'], ['F', 'скорость ×2'], ['H', 'к Ядру'], ['Space', 'пауза'],
  ];
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-3 backdrop-blur-sm" onClick={onClose}>
      <div className="max-h-[92vh] w-full max-w-full overflow-y-auto rounded-2xl border border-amber-500/30 bg-zinc-900 p-4 sm:max-w-lg sm:p-5" onClick={(e) => e.stopPropagation()}>
        <h3 className="text-lg font-black">УПРАВЛЕНИЕ</h3>
        <div className="mt-2 space-y-1 text-xs">{rows.map((r) => <div key={r[0]} className="flex gap-2"><b className="w-44 shrink-0 font-mono text-amber-300">{r[0]}</b><span className="text-zinc-300">{r[1]}</span></div>)}</div>
        <div className="mt-3 space-y-1.5 text-xs leading-snug text-zinc-300">
          <p><b className="text-amber-300">Тьма:</b> юниты и дроиды в темноте вдвое медленнее, турели не видят цели без света. Свет демаскирует базу.</p>
          <p><b className="text-cyan-300">ЛЭП:</b> опоры соединяются в единую сеть. Перегрузка жжёт кабель, длинные линии теряют мощность. Враг может врезать «узел-вампир».</p>
          <p><b className="text-lime-300">Конвейеры:</b> свободные линии по кратчайшему пути. Юниты проходят поверх. Линию можно перерезать.</p>
          <p><b className="text-purple-300">Порода:</b> сланец — быстро, гранит — после «Твёрдых пород», обсидиан — никогда.</p>
        </div>
        <button onClick={onClose} className="mt-4 w-full rounded-xl bg-amber-500 py-2 font-bold text-black hover:bg-amber-400">Понятно</button>
      </div>
    </div>
  );
}

function GameOver({ over, diff, name, setName, saved, onSave, onRestart, onMenu, scores }: any) {
  const s = over.s; const win = over.o === 1;
  return (
    <div className="absolute inset-0 z-40 flex items-center justify-center overflow-y-auto bg-black/80 p-4 backdrop-blur-sm">
      <div className={`w-full max-w-md rounded-2xl border bg-zinc-900/95 p-6 text-center ${win ? 'border-emerald-500/40' : 'border-red-500/40'}`}>
        <div className={`mx-auto mb-2 flex h-14 w-14 items-center justify-center rounded-2xl ${win ? 'bg-emerald-500/15 text-emerald-400' : 'bg-red-500/15 text-red-400'}`}>{win ? <Trophy size={28} /> : <Skull size={28} />}</div>
        <h2 className={`text-3xl font-black ${win ? 'text-emerald-300' : 'text-red-300'}`}>{win ? 'ПОБЕДА' : 'ПОРАЖЕНИЕ'}</h2>
        <p className="mt-1 text-xs text-zinc-400">{win ? 'Ядро врага уничтожено. Подземелье наше.' : 'Ваше ядро разрушено. Сеть не выдержала.'}</p>
        <div className="mt-3 grid grid-cols-4 gap-2 text-center">
          {[['Очки', s.score], ['Убито', s.stats.kills], ['Снесено', s.stats.razed], ['Линий', s.stats.cut]].map((r: any) => <div key={r[0]} className="rounded-xl bg-white/5 p-2"><div className="text-lg font-black text-amber-300">{r[1]}</div><div className="text-[9px] uppercase text-zinc-500">{r[0]}</div></div>)}
        </div>
        <div className="mt-1 text-[11px] text-zinc-500">Волн: {s.stats.waves} · Время: {fmt(s.time)} · {DIFFS[diff].n}</div>
        {!saved ? (
          <div className="mt-3 flex gap-2"><input value={name} onChange={(e) => setName(e.target.value.slice(0, 16))} className="min-w-0 flex-1 rounded-xl border border-amber-500/30 bg-black/40 px-3 py-2 text-sm outline-none" placeholder="Позывной" /><button onClick={onSave} className="rounded-xl bg-amber-500 px-3 py-2 text-sm font-bold text-black hover:bg-amber-400">В зал славы</button></div>
        ) : <div className="mt-3 text-xs font-semibold text-emerald-300">✓ Сохранено</div>}
        <div className="mt-3 max-h-28 overflow-y-auto text-left text-xs">{scores.slice(0, 5).map((sc: Score, i: number) => <div key={i} className="flex justify-between border-b border-white/5 py-0.5"><span>{i + 1}. {sc.name} <span className="text-zinc-500">{sc.win ? 'победа' : 'бой'} · {fmt(sc.time)}</span></span><b className="font-mono text-amber-200">{sc.score}</b></div>)}</div>
        <div className="mt-4 flex gap-2"><button onClick={onRestart} className="flex flex-1 items-center justify-center gap-2 rounded-xl bg-amber-500 py-2.5 font-bold text-black hover:bg-amber-400"><RotateCcw size={15} /> Реванш [R]</button><button onClick={onMenu} className="flex items-center gap-2 rounded-xl border border-white/15 bg-white/5 px-4 py-2.5 hover:bg-white/10"><Home size={15} /> Меню</button></div>
      </div>
    </div>
  );
}

function Menu({ diff, setDiff, scores, onStart }: { diff: number; setDiff: (d: number) => void; scores: Score[]; onStart: () => void }) {
  const [help, setHelp] = useState(false);
  const feats = [
    { i: Pickaxe, t: 'Бурение и тьма', d: 'Старт в замкнутой пещере. Сланец, гранит, обсидиан. Свет — оружие и уязвимость.' },
    { i: Zap, t: 'Единая энергосеть', d: 'Опоры ЛЭП, пролёты, перегрузка, потери, вампиры-диверсанты.' },
    { i: Route, t: 'Свободные конвейеры', d: 'Линии сами огибают стены. Юниты ходят поверх. Линию можно перерезать.' },
    { i: Cpu, t: 'Модульные цепочки', d: 'Руда → слитки → сталь → шасси + орудия → танк.' },
    { i: FlaskConical, t: 'Древо технологий', d: '3 ветки × 4 уровня. Терминал физически поглощает ресурсы.' },
    { i: Crosshair, t: 'Война в тенях', d: 'Танки бурят туннели, кроты ставят вампиров, турели слепы без света.' },
  ];
  return (
    <div className="relative flex h-screen w-screen flex-col overflow-y-auto bg-[#030407] text-zinc-100">
      <div className="pointer-events-none fixed inset-0 bg-[radial-gradient(ellipse_at_20%_0%,rgba(245,158,11,0.16),transparent_55%),radial-gradient(ellipse_at_90%_100%,rgba(34,211,238,0.10),transparent_50%),radial-gradient(ellipse_at_60%_30%,rgba(168,85,247,0.08),transparent_50%)]" />
      <div className="pointer-events-none fixed inset-0 opacity-[0.08]" style={{ backgroundImage: 'linear-gradient(rgba(255,255,255,0.5) 1px, transparent 1px), linear-gradient(90deg, rgba(255,255,255,0.5) 1px, transparent 1px)', backgroundSize: '32px 32px' }} />
      <div className="relative z-10 mx-auto flex w-full max-w-3xl flex-1 flex-col items-center px-4 py-8">
        <div className="flex items-center gap-2 rounded-full border border-amber-500/30 bg-amber-500/10 px-3 py-1 text-[11px] font-bold uppercase tracking-widest text-amber-300"><Pickaxe size={12} /> Rust · Bevy · WASM</div>
        <h1 className="mt-3 text-center text-4xl font-black leading-none tracking-tight sm:text-6xl">DEEP VEIN<span className="block bg-gradient-to-r from-amber-400 via-orange-500 to-cyan-400 bg-clip-text text-transparent">LOGISTICS</span></h1>
        <p className="mt-2 text-center text-sm text-zinc-400">«Глубинная Жила» — подземная RTS: бурите породу, освещайте туннели, стройте логистику и рвите сети врага.</p>
        <div className="mt-5 grid w-full gap-2 sm:grid-cols-3">{feats.map((f) => { const Ic = f.i; return <div key={f.t} className="rounded-xl border border-white/10 bg-white/[0.04] p-3"><Ic size={17} className="text-amber-400" /><div className="mt-1 text-sm font-bold">{f.t}</div><div className="text-xs leading-snug text-zinc-400">{f.d}</div></div>; })}</div>
        <div className="mt-5 grid w-full grid-cols-3 gap-2">{DIFFS.map((d, i) => <button key={d.n} onClick={() => setDiff(i)} className={`rounded-xl border p-2.5 text-center ${diff === i ? 'border-amber-400 bg-amber-500/15' : 'border-white/10 bg-white/[0.04] hover:border-white/25'}`}><div className={`text-sm font-black ${diff === i ? 'text-amber-300' : ''}`}>{d.n}</div><div className="mt-0.5 hidden text-[11px] text-zinc-400 sm:block">{d.d}</div></button>)}</div>
        <button onClick={onStart} className="mt-5 flex w-full items-center justify-center gap-2 rounded-2xl bg-gradient-to-r from-amber-500 to-orange-600 px-6 py-4 text-lg font-black uppercase text-black shadow-[0_8px_40px_rgba(245,158,11,0.35)] hover:from-amber-400 hover:to-orange-500 sm:w-auto sm:min-w-[320px]"><Play size={20} /> Спуститься</button>
        <div className="mt-2 text-[11px] text-zinc-500">Матч 20–40 минут · уничтожьте ядро врага на северо-востоке</div>
        <button onClick={() => setHelp(true)} className="mt-3 flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/5 px-4 py-2 text-xs font-semibold hover:bg-white/10"><HelpCircle size={14} /> Управление</button>
        {scores.length > 0 && <div className="mt-4 w-full max-w-md rounded-xl border border-white/10 bg-white/[0.03] p-3"><div className="mb-1 flex items-center gap-1.5 text-xs font-bold text-amber-300"><Trophy size={13} /> Зал славы</div>{scores.slice(0, 5).map((sc, i) => <div key={i} className="flex justify-between py-0.5 text-xs"><span>{i + 1}. {sc.name} <span className="text-zinc-500">· {sc.win ? 'победа' : 'бой'} · {fmt(sc.time)}</span></span><b className="font-mono text-amber-200">{sc.score}</b></div>)}</div>}
        <div className="mt-4 flex items-center gap-2 text-[10px] text-zinc-600"><Gauge size={12} /> Ядро симуляции — Rust (crates/sim), в браузере выполняется как WASM</div>
      </div>
      {help && <Help onClose={() => setHelp(false)} />}
    </div>
  );
}
