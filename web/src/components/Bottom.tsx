import { useEffect, useState } from 'react';
import {
  Pickaxe, Route, Zap, Layers, FlaskConical, Hammer, Factory, Shield, Package,
} from 'lucide-react';
import type { Game } from '../dvl/game';
import type { Snap, UiState } from '../dvl/types';
import { BCOL, ICOL } from '../dvl/tables';
import { texUrl } from '../dvl/textures';

const CATS = [
  { n: 'Бурение', ic: Hammer }, { n: 'Заводы', ic: Factory }, { n: 'Энергия', ic: Zap },
  { n: 'Оборона', ic: Shield }, { n: 'Склады', ic: Package }, { n: 'Наука', ic: FlaskConical },
];

export default function Bottom({ s, ui, g }: { s: Snap; ui: UiState; g: () => Game | null }) {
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
                  {texUrl(b.id) ? (
                    <img src={texUrl(b.id)} className="h-5 w-5 object-cover rounded-sm border border-white/20 drop-shadow" alt={b.name} />
                  ) : (
                    <span className="flex h-4 w-4 items-center justify-center rounded-sm text-[9px] font-black text-black" style={{ background: BCOL[b.id] }}>{b.key || '·'}</span>
                  )}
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
