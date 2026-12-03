{
  description = "Deep Vein Logistics / Глубинная жила — подземная фабрика-RTS (Rust + Bevy, Wayland-only)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    # Тулчейн с целью wasm32-unknown-unknown — для devShell и обоих пакетов.
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      # Чисто NixOS/Linux: других платформ у проекта нет.
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      pkgsFor = system: import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };
      toolchainFor = pkgs: pkgs.rust-bin.stable.latest.default.override {
        targets = [ "wasm32-unknown-unknown" ];
        extensions = [ "rust-src" "rustfmt" "clippy" ];
      };
      # Пакеты собираются тем же rust-overlay тулчейном, что и devShell:
      # rustc из nixpkgs может отставать от MSRV свежих зависимостей.
      rustPlatformFor = pkgs: pkgs.makeRustPlatform {
        cargo = toolchainFor pkgs;
        rustc = toolchainFor pkgs;
      };
      nativeFor = pkgs: pkgs.callPackage ./nix/package.nix {
        rustPlatform = rustPlatformFor pkgs;
      };
      webFor = pkgs: pkgs.callPackage ./nix/web.nix {
        rustPlatform = rustPlatformFor pkgs;
      };
    in
    {
      # NixOS-модуль: игра и веб-сервис включаются опциями (см. nix/README.md).
      nixosModules.default = import ./nix/nixos-module.nix self;
      nixosModule = self.nixosModules.default;

      # Оверлей с нативным пакетом для системной установки.
      overlays.default = final: prev: {
        deep-vein-logistics = final.callPackage ./nix/package.nix { };
      };

      packages = forAllSystems (system:
        let pkgs = pkgsFor system; in
        {
          deep-vein-logistics = nativeFor pkgs;
          default = self.packages.${system}.deep-vein-logistics;
          # Браузерная версия: serve.py + dist/ (см. nix/web.nix).
          web = webFor pkgs;
        });

      apps = forAllSystems (system:
        let
          pkgs = pkgsFor system;
          native = nativeFor pkgs;
        in
        {
          default = {
            type = "app";
            program = "${native}/bin/deep-vein-logistics";
          };
          web = {
            type = "app";
            program = pkgs.lib.getExe (pkgs.writeShellApplication {
              name = "deep-vein-web";
              runtimeInputs = [ pkgs.python3 ];
              text = ''
                echo "Откройте http://localhost:''${1:-4173}/"
                exec python3 ${webFor pkgs}/serve.py "''${1:-4173}"
              '';
            });
          };
        });

      devShells = forAllSystems (system:
        let
          pkgs = pkgsFor system;
          rustToolchain = toolchainFor pkgs;
        in
        {
          default = pkgs.mkShell {
            name = "deep-vein-dev";
            packages = with pkgs; [
              rustToolchain
              rust-analyzer
              # Быстрая линковка cargo (.cargo/config.toml): clang — драйвер,
              # mold — сам линкер (рекомендация Bevy setup guide).
              clang
              mold
              pkg-config
              nodejs
              python3
              # Запуск нативного клиента прямо из shell (Wayland-only, без X11):
              alsa-lib
              udev
              vulkan-loader
              libGL
              libxkbcommon
              wayland
            ];

            # bevy/wgpu грузят Vulkan, GL и Wayland динамически.
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [
              vulkan-loader libGL libxkbcommon wayland alsa-lib udev
            ]);
            RUST_SRC_PATH = "${rustToolchain}/lib/rustlib/src/rust/library";

            shellHook = ''
              echo "Deep Vein Logistics — dev shell (NixOS, Wayland-only)"
              echo "  ./run-native.sh               нативный клиент через cargo"
              echo "  ./scripts/build-sim-wasm.sh   ядро -> WASM для веб-версии"
              echo "  npm run build --prefix web    сборка веба в web/dist"
              rustc --version
              # Node-зависимости веба: ставятся сами при первом входе в shell
              # и при изменении package-lock.json, чтобы `npm run` не падал с
              # "vite: command not found". Только из корня репозитория.
              if [ -f web/package.json ] && { [ ! -d web/node_modules ] || [ web/package-lock.json -nt web/node_modules/.package-lock.json ]; }; then
                echo "Installing web/node_modules (npm ci)..."
                npm ci --prefix web --ignore-scripts --no-audit --no-fund || echo "WARNING: npm ci failed — run it manually" >&2
              fi
            '';
          };
        });

      formatter = forAllSystems (system: (pkgsFor system).nixfmt);
    };
}
