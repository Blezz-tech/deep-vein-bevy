# Браузерная версия: Rust-ядро -> wasm32 -> base64 -> Vite-сборка.
#
# Результат — самодостаточный каталог: serve.py + dist/index.html.
# Запуск:  nix build .#web && ./result/serve.py 4173   (или nix run .#web)
{
  lib,
  rustPlatform,
  buildNpmPackage,
}:

let
  version = "0.1.0";

  repoSrc = lib.cleanSourceWith {
    src = ../.;
    filter = path: type:
      let base = baseNameOf path; in
      !(builtins.elem base [
        "web" "shots" "target" "node_modules" "result" ".git"
        "flake.nix" "flake.lock"
        "devenv.nix" "devenv.yaml" "devenv.lock" ".envrc" ".devenv"
      ]);
  };

  # Чистый wasm-артефакт ядра (тот же байткод, что даёт scripts/build-sim-wasm.sh).
  simWasm = rustPlatform.buildRustPackage {
    pname = "deep-vein-sim-wasm";
    inherit version;
    src = repoSrc;
    cargoLock.lockFile = ../Cargo.lock;
    doCheck = false;
    # buildRustPackage ставит бинарник через cargo install — для wasm-библиотеки
    # это не нужно, подменяем фазы сборкой под wasm32.
    buildPhase = ''
      runHook preBuild
      cargo build --release --target wasm32-unknown-unknown \
        -p deep-vein-sim --lib --offline --locked
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      install -Dm644 target/wasm32-unknown-unknown/release/deep_vein_sim.wasm \
        $out/deep_vein_sim.wasm
      runHook postInstall
    '';
  };
in
buildNpmPackage {
  pname = "deep-vein-logistics-web";
  inherit version;

  src = lib.cleanSourceWith {
    src = ../web;
    filter = path: type:
      let base = baseNameOf path; in
      !(builtins.elem base [ "node_modules" "dist" ".vite" ]);
  };

  # Хеш npm-зависимостей вычисляется только через Nix: при первом
  # `nix build .#web` Nix покажет правильный хеш в ошибке — впишите его сюда.
  # См. nix/README.md («Первый запуск»).
  npmDepsHash = lib.fakeHash;

  # Вшиваем свежий wasm тем же форматом, что scripts/build-sim-wasm.sh,
  # поэтому собранный base64 совпадает с разработческим.
  postPatch = ''
    {
      printf '// АВТОГЕНЕРАЦИЯ: scripts/build-sim-wasm.sh (Rust-ядро crates/sim → wasm32-unknown-unknown).\n'
      printf 'export const WASM_BASE64 = "'
      base64 -w0 ${simWasm}/deep_vein_sim.wasm
      printf '";\n'
    } > src/dvl/wasmData.ts
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/dist
    cp -r dist/* $out/dist/
    cp serve.py $out/serve.py
    test -f $out/dist/index.html
    runHook postInstall
  '';

  meta = with lib; {
    description = "Deep Vein Logistics — браузерная версия (WASM-ядро + статический сервер)";
    homepage = "https://github.com/Blezz-tech/deep-vein-bevy";
    platforms = platforms.linux;
  };
}
