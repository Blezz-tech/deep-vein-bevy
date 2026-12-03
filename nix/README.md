# Nix-слой проекта (NixOS, других платформ нет)

Весь проект собирается и запускается только через Nix. Никаких `apt-get`,
`rustup`, Windows-сборок и X11-библиотек. Два инструмента, две зоны
ответственности:

- **devenv** (`devenv.nix`, `devenv.yaml`) — среда разработки: тулчейн,
  shell, проверки, dev-сервер, git-хуки.
- **flake** (`flake.nix`, `nix/`) — воспроизводимые сборки: пакеты,
  приложения и системный модуль. `devShell` во флейке нет специально.

Оба читают один nixpkgs (`nixos-26.11`): `flake.lock` пинит его для сборок,
`devenv.lock` — для shell. Закоммитьте оба.

## Состав

- `../devenv.nix` — окружение: Rust stable + `wasm32-unknown-unknown`
  (rust-overlay, как раньше), Node для `web/` (npm, автоустановка
  `node_modules`), Python3, Wayland/Vulkan-библиотеки для запуска клиента
  из shell, `LD_LIBRARY_PATH`, задачи `check:*`, процесс vite, git-хуки.
- `../devenv.yaml` — пины окружения (`nixpkgs`, `rust-overlay`, `git-hooks`).
- `../devenv.lock` — lock devenv (создаётся сам при первом запуске).
- `../.envrc` — автовход через direnv (`devenv direnvrc`).
- `../flake.nix` — только сборки: inputs (`nixpkgs/nixos-26.11`,
  `rust-overlay` для wasm-цели веб-пакета), пакеты, приложения, модуль.
- `package.nix` — нативный клиент (`buildRustPackage`, Wayland-only):
  `nix build .#deep-vein-logistics`.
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

1. Поставьте devenv и direnv (NixOS):
   `environment.systemPackages = with pkgs; [ devenv direnv ];`,
   затем `sudo nixos-rebuild switch` (в nixpkgs 26.11 — devenv 2.4.0).
2. В корне репозитория: `direnv allow` — shell включится сам при каждом `cd`
   (`.envrc` уже лежит в корне). Без direnv: `devenv shell`.
3. При первом запуске devenv создаст `devenv.lock` — закоммитьте его.
4. `nix run .#` — собрать и запустить нативную игру.
5. `nix run .#web [порт]` — собрать и раздать веб-версию
   (по умолчанию `http://localhost:4173/`).
6. `devenv tasks run check` — все проверки (cargo, wasm, npm, unittest).
7. `devenv up` — vite dev-сервер веб-версии (доставит `node_modules`, если надо).

## Обслуживание хешей и локов

- `devenv.lock` — пин окружения. Обновление: `devenv update`
  (и `nix flake update` рядом, чтобы shell и сборки не разъезжались
  по разным ревизиям nixpkgs), затем закоммитить оба.
- `Cargo.lock` — общий для cargo и обоих Rust-пакетов. После изменения
  зависимостей в `crates/*/Cargo.toml` обновите его из shell
  (`cargo check` допишет недостающее минимально, `cargo update` поднимет всё)
  и закоммитьте: `nix build` и CI используют его как есть.
- `npmDepsHash` в `web.nix` — хеш npm-зависимостей. После изменения
  `web/package-lock.json` запустите `nix build .#web`, скопируйте правильный
  хеш из текста ошибки (`got: sha256-...`) в `web.nix` и закоммитьте.

## Проверки

```sh
devenv tasks run check             # cargo + wasm + npm + unittest разом
devenv tasks run check:rust        # только Rust (check/test/clippy/headless)
devenv tasks run sim:wasm          # пересобрать WASM-ядро для веба
devenv tasks run check:web         # wasm + npm ci/typecheck/build
devenv tasks run check:python      # python-тесты
nix build .#deep-vein-logistics    # нативный пакет
nix build .#web                    # веб-пакет
./run-native.sh                    # игра через cargo из shell
nix fmt                            # форматирование .nix файлов
```

Те же проверки (кроме `nix build .#web`, пока в `web.nix` не вписан настоящий
`npmDepsHash`) выполняет CI, см. `.github/workflows/check.yml`.

## Git-хуки

При входе в shell devenv ставит pre-commit хуки: `rustfmt`, `nixfmt`
и `shellcheck` — на каждый коммит, `clippy` — на push. Проверка без
коммита: `devenv test` (прогоняет задачи `check:*` и все хуки).
