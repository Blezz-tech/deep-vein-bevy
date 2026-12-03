# Браузерный билд: Rust -> wasm32-unknown-unknown -> wasm-bindgen -> wasm-opt.
#
# Результат — самодостаточный каталог: index.html, pkg/engine.js, pkg/engine.bin
# и .gz-копии. Запуск:
#   nix build .#web && cd result && python3 serve.py 4173
#
# Статически это называется fetchgit-подобной сборкой: wasm-bindgen и cargo
# обязаны отработать при сборке, поэтому билд выполняется в derivations.
{
  lib,
  rustPlatform,
  wasm-bindgen-cli,
  binaryen,
  gzip,
  python3,
}:

rustPlatform.buildRustPackage {
  pname = "deep-vein-logistics-web";
  version = "0.1.0";
  src = lib.cleanSourceWith {
    src = ../.;
    filter = path: type:
      let base = baseNameOf path; in
      !(builtins.elem base [ "web" "shots" "devtools" "target" "node_modules" "result" "flake.nix" "flake.lock" ]);
  };
  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [ wasm-bindgen-cli binaryen gzip python3 ];

  # Собираем только под wasm; никаких нативных зависимостей не тянем.
  doCheck = false;
  CARGO_BUILD_TARGET = "wasm32-unknown-unknown";
  CARGO_PROFILE = "wasm-release";

  # buildRustPackage ставит бинарник через cargo install — для wasm он не нужен,
  # поэтому подменяем install на сборку веб-каталога.
  buildPhase = ''
    runHook preBuild
    cargo build --profile wasm-release --target wasm32-unknown-unknown \
      --offline --locked
    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p /tmp/dvl-pkg $out/pkg
    wasm-bindgen --out-dir /tmp/dvl-pkg --target web \
      target/wasm32-unknown-unknown/wasm-release/deep-vein-logistics.wasm
    wasm-opt -Oz --strip-debug --strip-producers -all \
      /tmp/dvl-pkg/deep-vein-logistics_bg.wasm -o $out/pkg/engine.bin
    sed 's/deep-vein-logistics_bg\.wasm/engine.bin/g' \
      /tmp/dvl-pkg/deep-vein-logistics.js > $out/pkg/engine.js
    gzip -9 -kf $out/pkg/engine.bin $out/pkg/engine.js
    cp ${../index.html} $out/index.html
    cp ${../web/serve.py} $out/serve.py
    test -s $out/pkg/engine.bin
    echo "engine.bin: $(stat -c%s $out/pkg/engine.bin) байт"
    echo "engine.bin.gz: $(stat -c%s $out/pkg/engine.bin.gz) байт"
    runHook postInstall
  '';
}
