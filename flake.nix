{
  description = "Deep Vein Logistics / Глубинная жила — подземная фабрика-RTS на Rust + Bevy";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-24.11";
    flake-utils.url = "github:numtide/flake-utils";
    # Нужен только для devShell: даёт pinned-тулчейн с целью wasm32-unknown-unknown.
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    let
      # Модуль NixOS не зависит от системы — выносим его отдельно.
      nixosModules.default = import ./nix/nixos-module.nix self;
    in
    {
      inherit nixosModules;
      nixosModule = self.nixosModules.default;

      # Пакет нативного билда для произвольной системы (в т.ч. aarch64).
      overlays.default = final: prev: {
        deep-vein-logistics = final.callPackage ./nix/package.nix { };
      };
    }
    // flake-utils.lib.eachDefaultSystem (system:
      let
        overlays = [ rust-overlay.overlays.default (final: prev: {
          deep-vein-logistics = final.callPackage ./nix/package.nix {
          rustPlatform = final.makeRustPlatform {
            cargo = final.rust-bin.stable.latest.default;
            rustc = final.rust-bin.stable.latest.default;
          };
        };
        }) ];
        pkgs = import nixpkgs { inherit system overlays; };

        # Тулчейн для разработки: стабильный Rust + цель wasm32, плюс
        # wasm-bindgen-cli ровно той версии, что в Cargo.lock (иначе
        # wasm-bindgen ругается на несовпадение версий схемы).
        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          targets = [ "wasm32-unknown-unknown" ];
          extensions = [ "rustfmt" "clippy" "rust-src" ];
        };

        web = pkgs.callPackage ./nix/web.nix {
          rustPlatform = pkgs.makeRustPlatform { cargo = rustToolchain; rustc = rustToolchain; };
        };

        # Статический сервер с поддержкой Range/gzip — без него большой wasm
        # грузится одним куском и в браузере может оборваться.
        serve = pkgs.writeShellApplication {
          name = "deep-vein-serve";
          runtimeInputs = [ pkgs.python3 ];
          text = ''
            exec python3 ${web}/serve.py "''${1:-4173}"
          '';
        };
      in
      {
        packages = {
          default = pkgs.deep-vein-logistics;
          deep-vein-logistics = pkgs.deep-vein-logistics;
          # Браузерный билд: result/index.html + result/pkg/engine.bin(.gz)
          web = web;
          serve = serve;
        };

        apps = {
          default = flake-utils.lib.mkApp { drv = pkgs.deep-vein-logistics; };
          web = flake-utils.lib.mkApp {
            drv = pkgs.writeShellApplication {
              name = "deep-vein-web";
              runtimeInputs = [ pkgs.python3 ];
              text = ''
                echo "Откройте http://localhost:''${1:-4173}/"
                exec python3 ${web}/serve.py "''${1:-4173}"
              '';
            };
          };
        };

        devShells.default = pkgs.mkShell {
          name = "deep-vein-dev";
          packages = with pkgs; [
            rustToolchain
            wasm-bindgen-cli
            binaryen          # wasm-opt -Oz: 16.6 МБ -> 12.3 МБ
            python3
            gzip
            pkg-config
            # Нативное окно / wgpu
            alsa-lib
            udev
            vulkan-loader
            libGL
            libxkbcommon
            libX11
            libXcursor
            libXi
            libXrandr
            wayland
            # Проверки загрузчика в headless-браузере
            nodejs
            chromium
          ];

          # bevy/wgpu грузят вулкан и GL динамически.
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
            pkgs.vulkan-loader pkgs.libGL pkgs.libxkbcommon pkgs.wayland
          ];
          RUST_SRC_PATH = "${rustToolchain}/lib/rustlib/src/rust/library";
          # В песочнице NixOS-сборки bevy иногда хочет программный рендер.
          LIBGL_ALWAYS_SOFTWARE = "0";

          shellHook = ''
            echo "Deep Vein Logistics — dev shell"
            echo "  ./run-native.sh            нативный запуск"
            echo "  ./build-wasm.sh            браузерный билд в web/"
            echo "  ./nix/dev-serve.sh 4173    сервер предпросмотра"
            rustc --version
            wasm-bindgen --version
          '';
        };

        formatter = pkgs.nixfmt-rfc-style;
      });
}
