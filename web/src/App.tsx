import { useCallback, useEffect, useRef, useState } from 'react';
import { AlertTriangle, Pause, Zap, ZoomIn, ZoomOut } from 'lucide-react';
import { Game } from './dvl/game';
import type { UiState } from './dvl/types';
import { SK, loadScores, toastKind, type Score } from './components/shared';
import TopBar from './components/TopBar';
import Bottom from './components/Bottom';
import Selection from './components/Selection';
import { Help, SchemModal, TechModal } from './components/Modals';
import Menu, { GameOver } from './components/Menu';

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
