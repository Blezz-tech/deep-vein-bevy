# deep-vein-bevy — нативный клиент

Тонкая Bevy 0.15-оболочка над `deep-vein-sim`: ввод превращается в команды
ядра, JSON-снапшот — в рендер (карта текстурой «тайл на пиксель», мир одним
мешем) и HUD. Никаких собственных правил игры здесь нет.

Запуск: `cargo run --locked --release -p deep-vein-bevy` (или `./run-native.sh`
из корня). Требования: Vulkan, на Linux — X11/XWayland и dev-пакеты из
корневого README.
