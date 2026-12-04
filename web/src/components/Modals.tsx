import { FlaskConical, Layers, Trash2, X } from 'lucide-react';
import type { Game } from '../dvl/game';
import type { Defs, Snap } from '../dvl/types';

export function TechModal({ s, defs, g, onClose }: { s: Snap; defs: Defs; g: () => Game | null; onClose: () => void }) {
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

export function SchemModal({ s, g, onClose }: { s: Snap; g: () => Game | null; onClose: () => void }) {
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

export function Help({ onClose }: { onClose: () => void }) {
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
