# NixOS-модуль Deep Vein Logistics.
#
# Системная установка (flake):
#   nixpkgs.overlays = [ inputs.deep-vein.overlays.default ];
#   programs.deep-vein-logistics.enable = true;
#
# Или напрямую, без оверлея:
#   programs.deep-vein-logistics.package = inputs.deep-vein.packages.${pkgs.system}.default;
#
# Что делает модуль:
#   * ставит игру в systemPackages;
#   * при enable = true добавляет .desktop-ярлык в меню приложений;
#   * при web.enable = true поднимает systemd-сервис со статическим сервером
#     браузерной версии (Range + gzip), доступный на web.port (по умолчанию 4173);
#   * открывает порт в firewall только если явно задан web.openFirewall.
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
    enable = mkEnableOption "Deep Vein Logistics — подземная фабрика-RTS на Bevy";

    package = mkOption {
      type = types.package;
      default = defaultPackage;
      defaultText = lib.literalExpression "deep-vein-logistics";
      description = "Пакет с нативным бинарником игры.";
    };

    desktopEntry = mkOption {
      type = types.bool;
      default = true;
      description = "Добавить ярлык в меню приложений и на рабочий стол (путь: applications).";
    };

    # ВАЖНО про графику: wgpu на NixOS надёжнее всего работает через Vulkan.
    # С enable32Bit = true в nixpkgs для старых драйверов всё равно может
    # понадобиться 32-битный vulkan-loader — выносим подсказку в assertion.
    web = {
      enable = mkEnableOption "сервис браузерной версии игры";

      package = mkOption {
        type = types.package;
        default =
          if self ? packages && self.packages ? ${pkgs.stdenv.hostPlatform.system}
          then self.packages.${pkgs.system}.web
          else throw "Передайте programs.deep-vein-logistics.web.package вручную";
        defaultText = lib.literalExpression "deep-vein-logistics-web";
        description = "Каталог со собранным wasm-билдом (index.html + pkg/).";
      };

      port = mkOption {
        type = types.port;
        default = 4173;
        description = "Порт статического сервера.";
      };

      host = mkOption {
        type = types.str;
        default = "127.0.0.1";
        description = "Адрес прослушивания. 0.0.0.0 — доступ из локальной сети.";
      };

      openFirewall = mkOption {
        type = types.bool;
        default = false;
        description = "Открыть порт в firewall (включайте только для host = \"0.0.0.0\").";
      };

      user = mkOption {
        type = types.str;
        default = "deepvein";
        description = "Системный пользователь сервиса.";
      };

      group = mkOption {
        type = types.str;
        default = "deepvein";
        description = "Системная группа сервиса.";
      };
    };
  };

  config = mkIf cfg.enable (lib.mkMerge [
    {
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

    }

    (mkIf cfg.web.enable {
      users.users.${cfg.web.user} = {
        isSystemUser = true;
        group = cfg.web.group;
        description = "Deep Vein Logistics web server";
      };
      users.groups.${cfg.web.group} = { };

      systemd.services.deep-vein-logistics-web = {
        description = "Deep Vein Logistics — браузерный билд (статический сервер)";
        wantedBy = [ "multi-user.target" ];
        after = [ "network-online.target" ];
        wants = [ "network-online.target" ];

        serviceConfig = {
          Type = "simple";
          User = cfg.web.user;
          Group = cfg.web.group;
          WorkingDirectory = cfg.web.package;
          ExecStart = "${pkgs.python3}/bin/python3 ${cfg.web.package}/serve.py ${toString cfg.web.port}";
          # Серверу нужны только чтение билда и сеть — жёстко ограничиваем.
          NoNewPrivileges = true;
          PrivateTmp = true;
          PrivateDevices = true;
          ProtectSystem = "strict";
          ProtectHome = true;
          ProtectKernelTunables = true;
          ProtectKernelModules = true;
          ProtectControlGroups = true;
          RestrictAddressFamilies = [ "AF_INET" "AF_INET6" ];
          RestrictNamespaces = true;
          LockPersonality = true;
          MemoryDenyWriteExecute = false; # python3 c-расширения
          SystemCallArchitectures = "native";
          Restart = "on-failure";
          RestartSec = 2;
        };

        environment = {
          PYTHONUNBUFFERED = "1";
          HOST = cfg.web.host;
        };
      };

      networking.firewall.allowedTCPPorts = lib.optionals cfg.web.openFirewall [ cfg.web.port ];
    })
  ]);
}
