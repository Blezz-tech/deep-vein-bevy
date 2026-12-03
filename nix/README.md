# Nix-слой проекта (NixOS, других платформ нет)

Весь проект собирается и запускается только через Nix. Никаких `apt-get`,
`rustup`, Windows-сборок и X11-библиотек: один `flake.nix` в корне описывает
тулчейн, пакет и системный модуль.

## Состав

- `../flake.nix` — точка входа: inputs (`nixpkgs/nixos-26.11`,
  `rust-overlay`: тулчейн devShell и нативного пакета), пакет, приложение,
  devShell.
- `package.nix` — нативный клиент (`buildRustPackage`, Wayland-only):
  `nix build .#deep-vein-logistics`. Фазы сборки явные, т.к. корневой
  Cargo.toml — виртуальный манифест workspace.
- `nixos-module.nix` — системная установка: опция
  `programs.deep-vein-logistics.enable` и `.desktop`-ярлык.

Зачем пакет и модуль разделены: пакет отвечает «как из исходников получить
файлы», модуль — «как из пакета сделать часть NixOS-системы» (ярлык
в меню приложений). Без модуля всё это пришлось бы писать руками
в каждом `configuration.nix`.

## Первый запуск

1. `nix develop` — войти в shell (Rust, Wayland/Vulkan-библиотеки,
   `clang`+`mold` для быстрой линковки cargo).
   `flake.lock` уже закоммичен: он пинит версии всех зависимостей.
2. `nix run .#` — собрать и запустить нативную игру.
3. С `direnv` shell включается сам: в корне уже лежит `.envrc` (`use flake`),
   достаточно один раз выполнить `direnv allow`.

## Обслуживание хешей

- `Cargo.lock` — общий для cargo и Rust-пакета. После изменения
  зависимостей в `crates/*/Cargo.toml` обновите его из devShell
  (`cargo check` допишет недостающее минимально, `cargo update` поднимет всё)
  и закоммитьте: `nix build` и CI используют его как есть.

## Проверки

```sh
nix build .#deep-vein-logistics          # нативный пакет
nix develop --command ./run-native.sh   # игра через cargo из shell
nix fmt                                 # форматирование .nix файлов
```

Те же проверки выполняет CI, см. `.github/workflows/check.yml`.

Замечание: `rust-toolchain.toml` в корне нужен только rustup-установкам и
Nix-тулчейном игнорируется; оставлен как документация требуемых компонентов.
