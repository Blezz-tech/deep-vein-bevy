# deep-vein-sim — ядро симуляции

Детерминированные правила Deep Vein Logistics без зависимости от движка:
карта, бурение, свет/видимость, энергосеть на petgraph, свободные конвейеры,
производство, технологии, снабжение, бой, ИИ противника. Один и тот же код
выполняется нативно (через `crates/bevy`) и в браузере (WASM, C-ABI без импортов).

Все команды ниже — внутри `devenv shell` из корня репозитория.

- Тик 60 Гц (`Sim::tick`), детерминированный ГПСЧ, команды через
  `Sim::command` (JSON), состояние через `Sim::snapshot` / `dvl_bytes`.
- `src/bin/headless.rs` — прогон без графики с assert'ами:
  `cargo run -p deep-vein-sim --bin headless -- 900`.
- Целевые правила — в [GDD](../../docs/design/README.md); расхождения
  текущей реализации с GDD перечислены в [UNIFICATION.md](../../docs/UNIFICATION.md).

После любых изменений пересобрать веб-ядро: `./scripts/build-sim-wasm.sh`.
