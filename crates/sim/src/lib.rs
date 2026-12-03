//! Deep Vein Logistics — ядро симуляции.
//! `sim` — вся игровая логика (карта, тьма, ЛЭП на petgraph, свободные конвейеры, производство, ИИ).
//! `json` — снимок состояния и команды. Вызывается нативным Bevy-клиентом напрямую.
pub mod defs;
pub mod json;
pub mod map;
pub mod sim;
