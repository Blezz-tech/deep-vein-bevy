import { Trash2 } from 'lucide-react';
import type { Game } from '../dvl/game';
import type { Defs, Snap, UiState } from '../dvl/types';
import { BCOL } from '../dvl/tables';

export default function Selection({ s, ui, g, defs }: { s: Snap; ui: UiState; g: () => Game | null; defs: Defs }) {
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
