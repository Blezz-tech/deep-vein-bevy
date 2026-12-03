# Deep Vein Logistics — «Глубинная жила»

Подземная 2D RTS с видом сверху: бурение пещер, абсолютная тьма и свет,
единая энергосеть ЛЭП, свободные конвейеры-сплайны, модульные производственные
цепочки, древо технологий и диверсии. Победа — уничтожить вражеское Ядро,
не потеряв своё.

Замысел и целевые правила: [дизайн-документ](docs/design/README.md).
Как две старые версии были объединены в одну игру и что ещё не соответствует
дизайн-документу: [UNIFICATION.md](docs/UNIFICATION.md).

## Быстрый старт

### Нативная версия (Rust + Bevy 0.15, Vulkan)

```sh
cargo run --locked --release -p deep-vein-bevy
# или ./run-native.sh — то же самое
```

На Ubuntu/Debian для сборки нужны (только Wayland, без X11):

```sh
sudo apt-get install build-essential pkg-config libwayland-dev libxkbcommon-dev libudev-dev libasound2-dev
```

### Веб-версия (то же Rust-ядро в WASM + Canvas/React)

```sh
npm ci --prefix web --ignore-scripts --no-audit --no-fund
npm run build --prefix web
python3 web/serve.py 4173
```

Откройте `http://localhost:4173`. Сборка — один самодостаточный `index.html`
(ядро симуляции вшито в base64). После изменений в `crates/sim` сначала
пересоберите WASM:

```sh
./scripts/build-sim-wasm.sh
```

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
crates/sim/    Детерминированное ядро: правила, карта 128×128, свет, ЛЭП
               (petgraph), конвейеры, производство, ИИ. Без движка.
               Тик 60 Гц, команды и JSON-снапшоты, C-ABI для WASM,
               headless-бинарник для проверок.
crates/bevy/   Нативный клиент: Bevy 0.15 поверх того же ядра
               (ввод → команды, снапшот → рендер).
web/           Браузерный клиент: то же ядро в WASM + Canvas-рендер
               и HUD на React. serve.py — сервер для dist/.
scripts/       build-sim-wasm.sh — ядро → wasm32 → base64 в web/shell.
tests/         Python-тесты сервера и сборочного скрипта (stdlib only).
docs/design/   Целевой дизайн-документ (GDD), редакция 0.3.
```

Одно ядро — один источник правил. Оболочки не дублируют логику: натив и веб
выполняют один и тот же код симуляции.

## Проверки

```sh
cargo check --locked --all-targets
cargo test --locked
cargo clippy --locked --all-targets
cargo run --locked --release -p deep-vein-sim --bin headless -- 900
npm run typecheck --prefix web
npm run build --prefix web
python3 -m unittest discover -s tests -v
```

Те же шаги выполняет CI (`.github/workflows/check.yml`): задача `rust`
на Linux/Windows, задача `web` пересобирает WASM из исходников ядра и
публикует `web/dist/` как артефакт.

## Требования

- Rust stable через rustup (см. `rust-toolchain.toml`; lockfile требует
  современный тулчейн).
- Натив: видеодрайвер с Vulkan; только Wayland (без X11/XWayland).
- Веб: Node 22, Python 3.11+ (только стандартная библиотека).
