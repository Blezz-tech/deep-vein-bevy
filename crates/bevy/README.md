# deep-vein-bevy — нативный клиент

Тонкая Bevy 0.20-оболочка над `deep-vein-sim`: ввод превращается в команды
ядра, JSON-снапшот — в рендер (карта текстурой «тайл на пиксель», мир одним
мешем) и HUD. Никаких собственных правил игры здесь нет.

Запуск внутри `devenv shell` — `cargo run --locked --release -p deep-vein-bevy`
(то же делает `./run-native.sh` из корня), релизная сборка —
`devenv tasks run build` (бинарник `target/release/deep-vein-logistics`).
Требования: Vulkan и Wayland-сессия (X11/XWayland не поддерживаются).
