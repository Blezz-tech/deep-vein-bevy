# Deep Vein Logistics — devenv-окружение (NixOS, Wayland-only).
#
#   devenv shell            войти в shell (Rust stable + wasm32, Node, Python)
#   devenv tasks run check  все проверки: cargo + wasm + npm + unittest
#   devenv tasks run build  релизные сборки: нативный бинарник + веб-версия
#   devenv up               vite dev-сервер для веб-версии
#   devenv test             проверки выше плюс git-хуки
#
# devenv — единственный Nix-инструмент проекта: флейка нет, всё (shell,
# проверки, сборки, CI) идёт отсюда. С direnv shell включается сам (.envrc);
# достаточно `direnv allow`.
# Справочник опций: https://devenv.sh/reference/options/
{ pkgs, lib, config, ... }:

{
  name = "deep-vein-dev";

  cachix = {
    enable = true;
    pull = [ "devenv" ];
  };

  # Rust stable (как раньше rust-overlay stable.latest) + цель под WASM-ядро.
  # Компоненты — строго из upstream-примера rust-wasm-cross: лишний rust-src
  # ронял оценку окружения (его нет в complete-профиле манифеста rustup).
  languages.rust = {
    enable = true;
    channel = "stable";
    targets = [ "wasm32-unknown-unknown" ];
    components = [
      "rustc"
      "cargo"
      "clippy"
      "rustfmt"
      "rust-analyzer"
      "rust-std"
    ];
  };

  # Node для web/: npm из того же nodejs, node_modules ставится сам
  # при входе в shell, если изменился package-lock.json.
  languages.javascript = {
    enable = true;
    # pkgs.nodejs вместо дефолтного nodejs-slim: полный nodejs точно есть
    # в nixos-26.11 (им пользовался старый devShell), а slim не подтверждён.
    package = pkgs.nodejs;
    directory = "./web";
    npm.enable = true;
    npm.install.enable = true;
  };

  # Python3 для serve.py и тестов (только стандартная библиотека).
  languages.python.enable = true;

  # Запуск нативного клиента прямо из shell: bevy/wgpu грузят Vulkan, GL
  # и Wayland динамически (Wayland-only, без X11).
  packages = with pkgs; [
    alsa-lib
    udev
    vulkan-loader
    libGL
    libxkbcommon
    wayland
  ];

  env.LD_LIBRARY_PATH = lib.makeLibraryPath (
    with pkgs; [
      vulkan-loader
      libGL
      libxkbcommon
      wayland
      alsa-lib
      udev
    ]
  );

  # Проверки: `devenv tasks run check` (то же в CI). Задачи rust/web/python
  # независимы и идут параллельно; сборке веба предшествует свежий WASM.
  # Релизные сборки: `devenv tasks run build` — бинарник
  # target/release/deep-vein-logistics плюс веб-каталог web/dist/.
  tasks = {
    "check:rust" = {
      exec = ''
        set -euo pipefail
        cargo check --locked --all-targets
        cargo test --locked
        cargo clippy --locked --all-targets
        cargo run --locked --release -p deep-vein-sim --bin headless -- 900
      '';
      before = [ "devenv:enterTest" ];
    };

    "sim:wasm" = {
      exec = "./scripts/build-sim-wasm.sh";
    };

    "check:web" = {
      exec = ''
        set -euo pipefail
        npm ci --prefix web --ignore-scripts --no-audit --no-fund
        npm run typecheck --prefix web
        npm run build --prefix web
      '';
      after = [ "sim:wasm" ];
      before = [ "devenv:enterTest" ];
    };

    "check:python" = {
      exec = "python3 -m unittest discover -s tests -v";
      before = [ "devenv:enterTest" ];
    };

    # Релизные сборки: `devenv tasks run build` (то же в CI). Флейка в репо
    # больше нет, поэтому артефакты собираются cargo/npm напрямую из shell.
    "build:native" = {
      exec = "cargo build --locked --release -p deep-vein-bevy";
    };

    "build:web" = {
      exec = ''
        set -euo pipefail
        npm ci --prefix web --ignore-scripts --no-audit --no-fund
        npm run build --prefix web
      '';
      after = [ "sim:wasm" ];
    };

    # Именованный корень сборок без exec (как встроенная devenv:enterTest):
    # точное совпадение побеждает префиксный поиск, поэтому
    # `devenv tasks run build` всегда гоняет обе задачи выше.
    "build" = {
      after = [ "build:native" "build:web" ];
    };

    # Установка npm-зависимостей для `devenv up`: пропускается, если
    # package-lock.json не менялся с прошлого успешного запуска.
    "web:install" = {
      exec = "npm ci --prefix web --no-audit --no-fund";
      execIfModified = [ "web/package-lock.json" ];
    };
  };

  # `devenv up`: vite dev-сервер. В `devenv test` процессы не нужны.
  processes = lib.optionalAttrs (!config.devenv.isTesting) {
    web-dev = {
      exec = "npm run dev --prefix web";
      after = [ "web:install" ];
    };
  };

  # Форматтеры и shellcheck — на каждый коммит, медленный clippy — на push.
  git-hooks.hooks = {
    rustfmt.enable = true;
    nixfmt.enable = true;
    shellcheck.enable = true;
    clippy = {
      enable = true;
      stages = [ "pre-push" ];
    };
  };
  git-hooks.settings.rust.cargoManifestPath = "./Cargo.toml";

  enterShell = ''
    echo "Deep Vein Logistics — devenv shell (NixOS, Wayland-only)"
    echo "  ./run-native.sh            нативный клиент через cargo"
    echo "  devenv tasks run check     все проверки (rust/web/python)"
    echo "  devenv up                  vite dev-сервер веб-версии"
    rustc --version
  '';
}
