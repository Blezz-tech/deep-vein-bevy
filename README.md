# Deep Vein Logistics — «Глубинная жила»

Подземная 2D RTS с видом сверху: бурение пещер, абсолютная тьма и свет,
единая энергосеть ЛЭП, свободные конвейеры-сплайны, модульные производственные
цепочки, древо технологий и диверсии. Победа — уничтожить вражеское Ядро,
не потеряв своё.

Замысел и целевые правила: [дизайн-документ](docs/design/README.md).
Как две старые версии были объединены в одну игру и что ещё не соответствует
дизайн-документу: [UNIFICATION.md](docs/UNIFICATION.md).

## Требования

- NixOS (или Nix с включёнными flakes — их требует devenv под капотом) —
  единственный поддерживаемый путь сборки и запуска. Ничего ставить вручную
  не надо, кроме devenv и direnv: `devenv shell` выдаёт Rust с wasm-целью,
  Node и Python, а `devenv tasks run build` — готовые артефакты.
- Нативная версия: Wayland-сессия и видеодрайвер с Vulkan. X11/XWayland
  не поддерживаются.

## Быстрый старт

```sh
direnv allow   # один раз: дальше shell с тулчейном включается сам
devenv tasks run build                 # релизные сборки: бинарник + веб-версия
./target/release/deep-vein-logistics   # нативная игра (Vulkan, Wayland-only)
python3 web/serve.py 4173              # веб-версия: http://localhost:4173/
```

При первом запуске devenv создаст `devenv.lock`: закоммитьте его, он пинит
версии всех зависимостей окружения.

## Разработка

```sh
devenv shell     # shell со всем тулчейном
```

С `direnv` shell включается сам: в корне уже лежит `.envrc`
(`devenv direnvrc`), достаточно один раз выполнить `direnv allow`.

Все команды ниже — внутри `devenv shell`.

### Нативная версия (Rust + Bevy 0.20, Vulkan)

```sh
./run-native.sh
# то же самое: cargo run --locked --release -p deep-vein-bevy
```

### Веб-версия (то же Rust-ядро в WASM + Canvas/React)

```sh
./scripts/build-sim-wasm.sh   # после изменений в crates/sim
npm ci --prefix web --ignore-scripts --no-audit --no-fund
npm run build --prefix web
python3 web/serve.py 4173
```

Откройте `http://localhost:4173`. Сборка — один самодостаточный `index.html`
(ядро симуляции вшито в base64).

### Headless-проверка правил (без графики)

```sh
cargo run --locked --release -p deep-vein-sim --bin headless -- 900
```

Прогоняет 900 игровых секунд: производство, исследование, ИИ, бой. В конце —
assert'ы (база ИИ построена, производство работало, технология открыта).

## Управление

| Ввод | Действие |
|---|---|
| WASD / стрелки / край экрана | Камера |
| Колесо | Зум |
| B + рамка | Разметить породу для бурения |
| C, клик по источнику → клик по приёмнику | Проложить конвейер |
| V / 1–0 и буквы | Опора ЛЭП / выбор постройки |
| ЛКМ / рамка | Выбор юнитов и зданий |
| ПКМ | Приказ / отмена / снос своей постройки |
| T / Q / E / G | Технологии / пипетка / схемы / сохранить схему |
| R / L / X | Поворот прожектора / фары / стоп |
| Space / F / H | Пауза / скорость ×2 / к Ядру |

Сенсорные: тап — действие, драг — камера/рамка, щипок — зум, долгое нажатие — ПКМ.
Целевые биндинги дизайн-документа отличаются (см. раздел 07 и DEC-06);
миграция запланирована, но не выполнена.

## Архитектура

```text
devenv.nix/yaml  Весь Nix-слой: shell, тулчейн, проверки, сборки, dev-сервер.
crates/sim/    Детерминированное ядро: правила, карта 128×128, свет, ЛЭП
               (petgraph), конвейеры, производство, ИИ. Без движка.
               Тик 60 Гц, команды и JSON-снапшоты, C-ABI для WASM,
               headless-бинарник для проверок.
crates/bevy/   Нативный клиент: Bevy 0.20 поверх того же ядра
               (ввод → команды, снапшот → рендер). Бинарник deep-vein-logistics.
web/           Браузерный клиент: то же ядро в WASM + Canvas-рендер
               и HUD на React. serve.py — сервер для dist/.
scripts/       build-sim-wasm.sh — ядро → wasm32 → base64 в web/shell.
tests/         Python-тесты сервера и сборочного скрипта (stdlib only).
docs/design/   Целевой дизайн-документ (GDD), редакция 0.3.
```

Одно ядро — один источник правил. Оболочки не дублируют логику: натив и веб
выполняют один и тот же код симуляции.

Почему `crates/` — это стандартный Cargo workspace: ядро и клиенты — отдельные
крейты с собственными зависимостями, но общим `Cargo.lock`. Сливать их в один
крейт нельзя: ядро обязано оставаться без движка (GDD §08), чтобы один и тот же
код выполнялся нативно и в WASM.

## Проверки

Внутри `devenv shell` — одной командой:

```sh
devenv tasks run check
```

Она же по частям (и то, что она выполняет):

```sh
cargo check --locked --all-targets
cargo test --locked
cargo clippy --locked --all-targets
cargo run --locked --release -p deep-vein-sim --bin headless -- 900
npm run typecheck --prefix web
npm run build --prefix web
python3 -m unittest discover -s tests -v
```

Релизные сборки:

```sh
devenv tasks run build   # target/release/deep-vein-logistics + web/dist/
```

Те же шаги выполняет CI (`.github/workflows/check.yml`): ставит Nix и devenv,
прогоняет `devenv tasks run check` и `devenv tasks run build`, публикует
`web/dist/` и нативный бинарник как артефакты.

## Системная установка (NixOS)

NixOS-модуля и пакетов в репозитории больше нет: весь Nix-слой — это devenv.
Для постоянной работы соберите один раз (`devenv tasks run build`) и запускайте
артефакты напрямую: `./target/release/deep-vein-logistics` для натива,
`python3 web/serve.py 4173` для веба (systemd-юнит при желании пишется руками
поверх этих команд).
