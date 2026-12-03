# NixOS-модуль Deep Vein Logistics (flake-only, других платформ нет).
#
# В configuration.nix / flake.nix системы:
#   inputs.deep-vein.url = "github:Blezz-tech/deep-vein-bevy";
#   nixpkgs.overlays = [ inputs.deep-vein.overlays.default ];
#   programs.deep-vein-logistics.enable = true;
#
# Что делает модуль:
#   * ставит игру в systemPackages;
#   * добавляет .desktop-ярлык в меню приложений.
self:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.deep-vein-logistics;
  inherit (lib) mkEnableOption mkOption mkIf types;

  defaultPackage =
    if self ? packages && self.packages ? ${pkgs.stdenv.hostPlatform.system}
    then self.packages.${pkgs.stdenv.hostPlatform.system}.default
    else pkgs.deep-vein-logistics;
in
{
  options.programs.deep-vein-logistics = {
    enable = mkEnableOption "Deep Vein Logistics — подземная фабрика-RTS (нативный клиент, Wayland)";

    package = mkOption {
      type = types.package;
      default = defaultPackage;
      defaultText = lib.literalExpression "deep-vein-logistics";
      description = "Пакет с нативным бинарником игры.";
    };

    desktopEntry = mkOption {
      type = types.bool;
      default = true;
      description = "Добавить ярлык в меню приложений.";
    };
  };

  config = mkIf cfg.enable {
    environment.systemPackages = [ cfg.package ]
      ++ lib.optionals cfg.desktopEntry [
        (pkgs.makeDesktopItem {
          name = "deep-vein-logistics";
          desktopName = "Deep Vein Logistics";
          genericName = "Стратегия";
          comment = "Подземная фабрика-RTS: бурите, автоматизируйте, штурмуйте чужое Ядро";
          exec = "${cfg.package}/bin/deep-vein-logistics";
          icon = "applications-games";
          categories = [ "Game" "StrategyGame" ];
          terminal = false;
          startupWMClass = "deep-vein-logistics";
        })
      ];
  };
}
