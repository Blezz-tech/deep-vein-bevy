# deep-vein-bevy — нативный клиент

Тонкая Bevy 0.20-оболочка над `deep-vein-sim`: ввод превращается в команды
ядра, JSON-снапшот — в рендер (карта текстурой «тайл на пиксель», мир одним
мешем) и HUD. Никаких собственных правил игры здесь нет.

Запуск: `nix run .#` из корня, или внутри `nix develop` —
`cargo run --locked -p deep-vein-bevy --features bevy/dynamic_linking`
(то же делает `./run-native.sh` из корня: dev-профиль, линкер Mold,
динамическая линковка Bevy). Бинарник называется `deep-vein-logistics`.
Требования: Vulkan и Wayland-сессия (X11/XWayland не поддерживаются).

Шрифт HUD (Fira Sans с кириллицей, OFL 1.1) лежит в `assets/fonts/` и вшит
в бинарник через `include_bytes!`: дефолтный шрифт Bevy 0.20 кириллицы
не имеет. Камера при старте центрируется на Ядре игрока.
