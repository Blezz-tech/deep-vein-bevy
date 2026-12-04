# Nix-слой проекта (NixOS, других платформ нет)

Весь проект собирается и запускается только через Nix. Никаких `apt-get`,
`rustup`, Windows-сборок и X11-библиотек: один `flake.nix` в корне описывает
тулчейн, пакеты и системный модуль.

## Состав

- `../flake.nix` — точка входа: inputs (`nixpkgs/nixos-26.11`,
  `rust-overlay`: тулчейн devShell и обоих пакетов), пакеты, приложения,
  devShell.
- `package.nix` — нативный клиент (`buildRustPackage`, Wayland-only):
  `nix build .#deep-vein-logistics`. Фазы сборки явные, т.к. корневой
  Cargo.toml — виртуальный манифест workspace.
- `web.nix` — браузерная версия в две ступени: сначала чистый wasm-артефакт
  ядра (`simWasm`), затем `buildNpmPackage` вшивает его в `wasmData.ts` тем же
  форматом, что `scripts/build-sim-wasm.sh`, и запускает `npm run build`.
  Результат: `serve.py + dist/`. Команда: `nix build .#web`.
- `nixos-module.nix` — системная установка: опция
  `programs.deep-vein-logistics.enable`, `.desktop`-ярлык и опциональный
  systemd-сервис веб-версии (`web.enable`, порт 4173).

Зачем пакет и модуль разделены: пакет отвечает «как из исходников получить
файлы», модуль — «как из пакета сделать часть NixOS-системы» (пользователь,
сервис, firewall, ярлык). Без модуля всё это пришлось бы писать руками
в каждом `configuration.nix`.

## Первый запуск

1. `nix develop` — войти в shell (Rust + wasm-цель, Node, Python,
   Wayland/Vulkan-библиотеки, `clang`+`mold` для быстрой линковки cargo).
   `flake.lock` уже закоммичен: он пинит версии всех зависимостей.
2. `nix run .#` — собрать и запустить нативную игру.
3. `nix run .#web [порт]` — собрать и раздать веб-версию
   (по умолчанию `http://localhost:4173/`).
4. С `direnv` shell включается сам: в корне уже лежит `.envrc` (`use flake`),
   достаточно один раз выполнить `direnv allow`.

## Обслуживание хешей

- `Cargo.lock` — общий для cargo и обоих Rust-пакетов. После изменения
  зависимостей в `crates/*/Cargo.toml` обновите его из devShell
  (`cargo check` допишет недостающее минимально, `cargo update` поднимет всё)
  и закоммитьте: `nix build` и CI используют его как есть.
- `npmDepsHash` в `web.nix` — хеш npm-зависимостей. После изменения
  `web/package-lock.json` запустите `nix build .#web`, скопируйте правильный
  хеш из текста ошибки (`got: sha256-...`) в `web.nix` и закоммитьте.

## Проверки

```sh
nix build .#deep-vein-logistics          # нативный пакет
nix build .#web                         # веб-пакет
nix develop --command ./run-native.sh   # игра через cargo из shell
nix fmt                                 # форматирование .nix файлов
```

Те же проверки (кроме `nix build .#web`, пока в `web.nix` не вписан настоящий
`npmDepsHash`) выполняет CI, см. `.github/workflows/check.yml`.

Замечание: `rust-toolchain.toml` в корне нужен только rustup-установкам и
Nix-тулчейном игнорируется; оставлен как документация требуемой цели
(`wasm32-unknown-unknown`) и компонентов.
