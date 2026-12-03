# deep-vein-sim — ядро симуляции

Детерминированные правила Deep Vein Logistics без зависимости от движка:
карта, бурение, свет/видимость, энергосеть на petgraph, свободные конвейеры,
производство, технологии, снабжение, бой, ИИ противника. Выполняется
нативно через `crates/bevy`; движково-независим и тестируется headless-прогоном.

Все команды ниже — внутри `nix develop` из корня репозитория.

- Тик 60 Гц (`Sim::tick`), детерминированный ГПСЧ, команды через
  `Sim::command` (JSON), состояние через `Sim::snapshot` / `Sim::map_bytes`.
- `src/bin/headless.rs` — прогон без графики с assert'ами:
  `cargo run -p deep-vein-sim --bin headless -- 900`.
- Целевые правила — в [GDD](../../docs/design/README.md); расхождения
  текущей реализации с GDD перечислены в [UNIFICATION.md](../../docs/UNIFICATION.md).
