{
  description = "Deep Vein Logistics / Глубинная жила — подземная фабрика-RTS (Rust + Bevy, Wayland-only)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    # Тулчейн с целью wasm32-unknown-unknown — для веб-пакета (nix/web.nix).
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
      webFor = pkgs: pkgs.callPackage ./nix/web.nix {
        rustPlatform = pkgs.makeRustPlatform {
          cargo = toolchainFor pkgs;
          rustc = toolchainFor pkgs;
        };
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
          deep-vein-logistics = pkgs.callPackage ./nix/package.nix { };
          default = self.packages.${system}.deep-vein-logistics;
          # Браузерная версия: serve.py + dist/ (см. nix/web.nix).
          web = webFor pkgs;
        });

      apps = forAllSystems (system:
        let
          pkgs = pkgsFor system;
          native = pkgs.callPackage ./nix/package.nix { };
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

      # Среды разработки здесь больше нет: shell, тулчейн и проверки описывает
      # devenv (см. devenv.nix, devenv.yaml, nix/README.md). Флейк отвечает
      # только за воспроизводимые сборки: пакеты, приложения и NixOS-модуль.
      formatter = forAllSystems (system: (pkgsFor system).nixfmt);
    };
}
