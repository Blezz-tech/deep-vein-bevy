import { Pickaxe, Zap, Wrench, Users, Eye, Trophy, FastForward, Pause, HelpCircle } from 'lucide-react';
import type { Game } from '../dvl/game';
import type { Snap, UiState } from '../dvl/types';
import { ICOL } from '../dvl/tables';
import { PHASES, STOCK, fmt } from './shared';

export default function TopBar({ s, ui, g }: { s: Snap; ui: UiState; g: () => Game | null }) {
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
