# Нативный (десктопный) билд Deep Vein Logistics.
#
# Сборка:      nix build .#deep-vein-logistics
# Запуск:      ./result/bin/deep-vein-logistics
# Для NixOS:   programs.deep-vein-logistics.enable = true (см. nix/nixos-module.nix)
{
  lib,
  stdenv,
  rustPlatform,
  pkg-config,
  makeWrapper,
  autoPatchelfHook,
  alsa-lib,
  udev,
  vulkan-loader,
  libGL,
  libxkbcommon,
  libX11,
  libXcursor,
  libXi,
  libXrandr,
  wayland,
  libiconv,
}:

rustPlatform.buildRustPackage {
  pname = "deep-vein-logistics";
  version = "0.1.0";

  # Только то, что реально нужно cargo: web/, shots/, devtools/, node_modules
  # в сборку не попадают.
  src = lib.cleanSourceWith {
    src = ../.;
    filter = path: type:
      let base = baseNameOf path; in
      !(builtins.elem base [
        "web" "shots" "devtools" "target" "node_modules" "result"
        "flake.nix" "flake.lock"
      ]);
  };

  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [ pkg-config makeWrapper ]
    ++ lib.optionals stdenv.isLinux [ autoPatchelfHook ];

  buildInputs = [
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
  ] ++ lib.optionals stdenv.isDarwin [ libiconv ];

  # Тесты не требуют GPU, но в песочнице NixOS-сборки bevy тянет лишнее время.
  doCheck = false;

  # Шрифт вшит через include_bytes!, поэтому assets/ копировать не нужно.

  postInstall = ''
    wrapProgram $out/bin/deep-vein-logistics \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath [
        vulkan-loader libGL libxkbcommon wayland alsa-lib udev
      ]}
  '';

  meta = with lib; {
    description = "Deep Vein Logistics — underground factory RTS (Bevy)";
    homepage = "https://github.com/example/deep-vein-logistics";
    license = licenses.mit;
    mainProgram = "deep-vein-logistics";
    platforms = platforms.linux ++ platforms.darwin;
  };
}
