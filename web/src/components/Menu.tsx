import { useState } from 'react';
import {
  Pickaxe, Route, Zap, Cpu, FlaskConical, Crosshair, Play, RotateCcw, Home, HelpCircle, Trophy, Skull, Gauge,
} from 'lucide-react';
import { DIFFS, fmt, type Score } from './shared';
import { Help } from './Modals';

export function GameOver({ over, diff, name, setName, saved, onSave, onRestart, onMenu, scores }: any) {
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

export default function Menu({ diff, setDiff, scores, onStart }: { diff: number; setDiff: (d: number) => void; scores: Score[]; onStart: () => void }) {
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
