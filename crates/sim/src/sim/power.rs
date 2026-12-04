//! Энергосеть на petgraph: топология, перетоки, потери, перегрев.
use super::*;
use crate::defs::*;
use std::collections::{BTreeMap, BTreeSet};
use petgraph::graph::{NodeIndex, UnGraph};
use petgraph::visit::EdgeRef;

impl Sim {
    // ═══ ЭНЕРГОСЕТЬ (petgraph) ═════════════════════════════════════════════════
    pub(crate) fn recompute_power(&mut self) {
        self.power_dirty = false;
        let mut g: UnGraph<u32, Edge> = UnGraph::with_capacity(self.buildings.len(), self.buildings.len() * 2);
        let mut node: BTreeMap<u32, NodeIndex> = BTreeMap::new();
        let mut pyl: Vec<(u32, f32, f32, f32, f32, f32, f32)> = Vec::new();
        for b in self.buildings.values() {
            let d = bdef(b.kind);
            if d.power != 0.0 || d.pylon.is_some() {
                node.insert(b.id, g.add_node(b.id));
                if let Some((span, cap)) = d.pylon { pyl.push((b.id, b.cx(), b.cy(), span, cap, if b.kind == B::Pylon2 { 0.5 } else { 1.0 }, b.size as f32)); }
            }
        }
        for i in 0..pyl.len() { for j in (i + 1)..pyl.len() {
            let (a, b) = (pyl[i], pyl[j]);
            let dist = (a.1 - b.1).hypot(a.2 - b.2);
            if dist <= a.3.min(b.3) && !self.burned.iter().any(|x| (x.0 == a.0 && x.1 == b.0) || (x.0 == b.0 && x.1 == a.0)) && self.map.los(a.1, a.2, b.1, b.2, false) {
                g.add_edge(node[&a.0], node[&b.0], Edge { len: dist, cap: a.4.min(b.4), kind: 0, load: 0.0, lk: a.5.max(b.5) });
            }
        } }
        for b in self.buildings.values() {
            let d = bdef(b.kind);
            if d.pylon.is_some() { continue; }
            let mut best: Option<(u32, f32)> = None;
            if b.kind == B::Siphon {
                if let Some(p) = self.buildings.get(&b.siphon_from) {
                    if bdef(p.kind).pylon.is_some() && (p.cx() - b.cx()).hypot(p.cy() - b.cy()) <= 3.6 { best = Some((p.id, (p.cx() - b.cx()).hypot(p.cy() - b.cy()))); }
                }
            } else {
                let r0 = WIRE_RADIUS + (b.size as f32 - 1.0) * 0.5;
                for p in pyl.iter() {
                    let r = r0 + (p.6 - 1.0) * 0.5;
                    let dist = (p.1 - b.cx()).hypot(p.2 - b.cy());
                    if dist <= r && best.map(|x| dist < x.1).unwrap_or(true) { best = Some((p.0, dist)); }
                }
            }
            if let Some((pid, dist)) = best {
                if let (Some(&a), Some(&c)) = (node.get(&b.id), node.get(&pid)) {
                    g.add_edge(a, c, Edge { len: dist, cap: f32::INFINITY, kind: 1, load: 0.0, lk: 1.0 });
                }
            }
        }
        // компоненты связности
        let mut comp: BTreeMap<u32, usize> = BTreeMap::new();
        let mut comps: Vec<(f32, f32, bool, u8)> = Vec::new(); // gen, dem, substation, team
        for &n in node.values() {
            if comp.contains_key(&g[n]) { continue; }
            let ci = comps.len();
            let (mut gen, mut dem, mut sub, mut team) = (0.0f32, 0.0f32, false, 0u8);
            let mut stack = vec![n];
            while let Some(c) = stack.pop() {
                if comp.contains_key(&g[c]) { continue; }
                comp.insert(g[c], ci);
                if let Some(b) = self.buildings.get(&g[c]) {
                    if b.kind != B::Siphon { team = b.team; }
                    let d = bdef(b.kind);
                    if b.kind == B::Substation { sub = true; }
                    if d.power > 0.0 && (b.kind != B::CoalGen || b.online) { gen += d.power; }
                    if d.power < 0.0 { dem += -d.power; }
                }
                for nb in g.neighbors(c) { if !comp.contains_key(&g[nb]) { stack.push(nb); } }
            }
            comps.push((gen, dem, sub, team));
        }
        // вампиры: считаем украденное, отдаём бонус чужой команде
        let mut lost = [0.0f32; 3];
        let mut gain = [0.0f32; 3];
        for b in self.buildings.values() {
            if b.kind != B::Siphon { continue; }
            if let Some(&ci) = node.get(&b.id).and_then(|n| comp.get(&g[*n])) {
                let eff = if comps[ci].1 <= comps[ci].0 { 1.0 } else { comps[ci].0 / comps[ci].1 };
                let st = SIPHON_KW * eff;
                lost[comps[ci].3 as usize] += st;
                gain[b.team as usize] += st;
            }
        }
        self.siphoned = lost;
        for c in comps.iter_mut() { if c.3 != TEAM_NEUTRAL { c.0 += gain[c.3 as usize]; } }
        // потоки: от каждого потребителя к ближайшему генератору (закон Кирхгофа в игре)
        let ids: Vec<u32> = node.keys().copied().collect();
        let mut effs: BTreeMap<u32, f32> = BTreeMap::new();
        let mut loss_of: BTreeMap<u32, f32> = BTreeMap::new();
        let mut loads: Vec<f32> = vec![0.0; g.edge_count()];
        for &cid in ids.iter() {
            let Some(b) = self.buildings.get(&cid) else { continue };
            let d = bdef(b.kind);
            if d.power >= 0.0 { effs.insert(cid, 1.0); continue; }
            let Some(&cn) = node.get(&cid) else { continue };
            let ci = comp[&g[cn]];
            let eff = if comps[ci].1 <= comps[ci].0 { 1.0 } else { (comps[ci].0 / comps[ci].1).max(0.0) };
            // Дейкстра до ближайшего генератора
            let mut dist: BTreeMap<NodeIndex, f32> = BTreeMap::new();
            let mut prev: BTreeMap<NodeIndex, (NodeIndex, usize)> = BTreeMap::new();
            let mut done: BTreeSet<NodeIndex> = BTreeSet::new();
            dist.insert(cn, 0.0);
            let mut gen_node: Option<NodeIndex> = None;
            loop {
                let cur = dist.iter().filter(|(k, _)| !done.contains(k)).min_by(|a, b| a.1.partial_cmp(b.1).unwrap()).map(|(k, v)| (*k, *v));
                let Some((c, cd)) = cur else { break };
                done.insert(c);
                if c != cn {
                    if let Some(bb) = self.buildings.get(&g[c]) {
                        let dd = bdef(bb.kind);
                        if dd.power > 0.0 && (bb.kind != B::CoalGen || bb.online) { gen_node = Some(c); break; }
                    }
                }
                for e in g.edges(c) {
                    let nb = e.target();
                    if done.contains(&nb) { continue; }
                    let nd = cd + e.weight().len;
                    if dist.get(&nb).map(|v| nd < *v).unwrap_or(true) { dist.insert(nb, nd); prev.insert(nb, (c, e.id().index())); }
                }
            }
            let mut loss = 0.0;
            if let Some(mut cur) = gen_node {
                while let Some((p, ei)) = prev.get(&cur).copied() {
                    let w = g.edge_weight(petgraph::graph::EdgeIndex::new(ei)).copied().unwrap();
                    loads[ei] += -d.power * eff;
                    if w.kind == 0 && !comps[ci].2 { loss += w.len * 0.002 * w.lk; }
                    cur = p;
                }
            }
            loss_of.insert(cid, loss.min(0.6));
            effs.insert(cid, (eff * (1.0 - loss.min(0.6))).clamp(0.0, 1.0));
        }
        for (ei, e) in g.edge_weights_mut().enumerate() { e.load = loads[ei]; }
        // перегрузка и перегорание
        let mut hot: BTreeMap<(u32, u32), f32> = BTreeMap::new();
        let mut burn: Vec<(u32, u32)> = Vec::new();
        for e in g.edge_references() {
            if e.weight().kind != 0 { continue; }
            let (a, b) = (g[e.source()], g[e.target()]);
            let key = if a < b { (a, b) } else { (b, a) };
            let mut h = self.edge_hot.get(&key).copied().unwrap_or(0.0);
            if e.weight().load > e.weight().cap { h += 1.0; } else { h = (h - 0.5).max(0.0); }
            if h >= 6.0 { burn.push(key); h = 0.0; }
            hot.insert(key, h);
        }
        self.edge_hot = hot;
        for k in burn {
            self.burned.push((k.0, k.1, 30.0));
            self.toasts.push("Кабель перегорел от перегрузки! Проложите дублирующую магистраль".into());
            if let (Some(a), Some(b)) = (self.buildings.get(&k.0), self.buildings.get(&k.1)) {
                let (x, y) = ((a.cx() + b.cx()) / 2.0, (a.cy() + b.cy()) / 2.0);
                self.events.push(vec![1.0, x, y, 1.5]);
            }
            self.power_dirty = true;
        }
        for b in self.buildings.values_mut() { b.eff = effs.get(&b.id).copied().unwrap_or(1.0); }
        self.comp_of = comp; self.comps = comps; self.loss_of = loss_of;
        self.graph = g;
        self.summarize();
    }

    /// Быстрое обновление баланса (без пересчёта графа): генераторы могли встать/заработать.

    /// Быстрое обновление баланса (без пересчёта графа): генераторы могли встать/заработать.
    pub(crate) fn refresh_power(&mut self) {
        let mut comps = self.comps.clone();
        for c in comps.iter_mut() { c.0 = 0.0; c.1 = 0.0; }
        for b in self.buildings.values() {
            if let Some(&ci) = self.comp_of.get(&b.id) {
                let d = bdef(b.kind);
                if d.power > 0.0 && (b.kind != B::CoalGen || b.online) { comps[ci].0 += d.power; }
                if d.power < 0.0 { comps[ci].1 += -d.power; }
            }
        }
        for b in self.buildings.values_mut() {
            if let Some(&ci) = self.comp_of.get(&b.id) {
                let eff = if comps[ci].1 <= comps[ci].0 { 1.0 } else { (comps[ci].0 / comps[ci].1).max(0.0) };
                let l = self.loss_of.get(&b.id).copied().unwrap_or(0.0);
                b.eff = (eff * (1.0 - l)).clamp(0.0, 1.0);
            }
        }
        self.comps = comps;
        self.summarize();
    }

    pub(crate) fn summarize(&mut self) {
        let mut p: [Pwr; 3] = [Pwr::default(); 3];
        for c in self.comps.iter() {
            let t = c.3 as usize;
            if t > 1 { continue; }
            p[t].gen += c.0; p[t].dem += c.1; p[t].comps += 1;
            p[t].eff = if p[t].dem <= p[t].gen { 1.0 } else { p[t].gen / p[t].dem.max(1.0) };
        }
        p[0].siph = self.siphoned[0]; p[1].siph = self.siphoned[1];
        self.pwr = p;
    }

}
