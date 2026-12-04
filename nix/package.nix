# Нативный клиент Deep Vein Logistics (Bevy + wgpu/Vulkan, Wayland-only).
#
# Сборка:  nix build .#deep-vein-logistics
# Запуск:  ./result/bin/deep-vein-logistics   (или nix run .#)
{
  lib,
  stdenv,
  rustPlatform,
  pkg-config,
  makeWrapper,
  autoPatchelfHook,
  clang,
  mold,
  alsa-lib,
  udev,
  vulkan-loader,
  libGL,
  libxkbcommon,
  wayland,
}:

rustPlatform.buildRustPackage {
  pname = "deep-vein-logistics";
  version = "0.1.0";

  # Только то, что нужно cargo: веб-оболочка, артефакты и служебные файлы
  # репозитория в сборку не попадают.
  src = lib.cleanSourceWith {
    src = ../.;
    filter = path: type:
      let base = baseNameOf path; in
      !(builtins.elem base [
        "web" "shots" "target" "node_modules" "result" ".git"
        "flake.nix" "flake.lock"
      ]);
  };

  cargoLock.lockFile = ../Cargo.lock;

  # Корневой Cargo.toml — виртуальный манифест workspace (пакета в нём нет),
  # поэтому фазы buildRustPackage по умолчанию (cargo install --path .) здесь
  # не работают: собираем бинарник клиента явно, как ./run-native.sh.
  buildPhase = ''
    runHook preBuild
    cargo build --release --locked --offline -p deep-vein-bevy
    runHook postBuild
  '';
  installPhase = ''
    runHook preInstall
    install -Dm755 target/release/deep-vein-logistics $out/bin/deep-vein-logistics
    runHook postInstall
  '';

  # clang+mold: репозиторный .cargo/config.toml задаёт linker="clang" +
  # -fuse-ld=mold, без них песочная сборка не слинкуется (и линкуется дольше).
  nativeBuildInputs = [ pkg-config makeWrapper clang mold ]
    ++ lib.optionals stdenv.hostPlatform.isLinux [ autoPatchelfHook ];

  # Wayland-only: никаких libX11/libXcursor/libXi/libXrandr.
  buildInputs = [
    alsa-lib
    udev
    vulkan-loader
    libGL
    libxkbcommon
    wayland
  ];

  # Тесты ядра гоняются в CI через devShell; в песочнице пакета они не нужны.
  doCheck = false;

  postInstall = ''
    wrapProgram $out/bin/deep-vein-logistics \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath [
        vulkan-loader libGL libxkbcommon wayland alsa-lib udev
      ]}
  '';

  meta = with lib; {
    description = "Deep Vein Logistics — подземная фабрика-RTS (нативный клиент, Wayland)";
    homepage = "https://github.com/Blezz-tech/deep-vein-bevy";
    mainProgram = "deep-vein-logistics";
    platforms = platforms.linux;
  };
}
