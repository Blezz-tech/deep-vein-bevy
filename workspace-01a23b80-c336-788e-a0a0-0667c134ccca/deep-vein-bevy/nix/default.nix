{ config, pkgs, lib, ... }:

# Установка Deep Vein Logistics на NixOS без flakes.
#
#   sudo cp nix/default.nix /etc/nixos/deep-vein-logistics.nix
#   # в configuration.nix:
#   imports = [ ./deep-vein-logistics.nix ];
#   programs.deep-vein-logistics.enable = true;
#   sudo nixos-rebuild switch
#
# Файл самодостаточен: подтягивает проект как локальный путь и собирает игру
# из исходников. Если проект лежит в другом месте — поправьте `srcPath`.
let
  srcPath = /home/user/deep-vein-bevy;

  # Пакет нативной игры.
  deep-vein-logistics = pkgs.callPackage (srcPath + "/nix/package.nix") { };
  deep-vein-logistics-web = pkgs.callPackage (srcPath + "/nix/web.nix") { };

  # Синтетический "self", чтобы переиспользовать flake-модуль без flakes.
  self = {
    packages.${pkgs.stdenv.hostPlatform.system} = {
      default = deep-vein-logistics;
      web = deep-vein-logistics-web;
    };
    overlays.default = final: prev: {
      deep-vein-logistics = deep-vein-logistics;
    };
  };
in
{
  imports = [ (import (srcPath + "/nix/nixos-module.nix") self) ];

  # Значения по умолчанию; можно убрать и настроить в configuration.nix.
  programs.deep-vein-logistics = {
    enable = true;
    desktopEntry = true;
    web.enable = false; # включите, если нужен сервис браузерной версии
    web.port = 4173;
  };
}
