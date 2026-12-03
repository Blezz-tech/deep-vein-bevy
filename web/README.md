# Deep Vein Web — браузерный клиент

React + Canvas-оболочка над Rust-ядром симуляции (`../crates/sim`),
скомпилированным в WASM. Вся логика правил — в ядре; здесь только ввод,
рендер, HUD и звуковая/текстовая подача (звука пока нет).

Все команды ниже — внутри `devenv shell` из корня репозитория.

## Состав

- `src/dvl/wasm.ts` — мост к ядру (C-ABI без импортов, снапшоты JSON).
- `src/dvl/wasmData.ts` — **автогенерация**: base64 WASM-ядра.
  Не править вручную, пересобирать скриптом ниже.
- `src/dvl/game.ts` — игровой цикл, ввод (мышь/клавиатура/тач), режимы.
- `src/dvl/render.ts` — Canvas-рендер: рельеф, свет, здания, линии, ЛЭП, юниты.
- `src/App.tsx` — меню, HUD, технологии, схемы, помощь, счёт.
- `serve.py` — сервер для собранного `dist/` (byte ranges + gzip, stdlib only).

## Команды

```sh
npm ci --ignore-scripts --no-audit --no-fund
npm run dev        # разработка (Vite)
npm run typecheck  # tsc --noEmit, должен быть чистым
npm run build      # dist/index.html — один самодостаточный файл
python3 serve.py 4173   # раздача dist/ (после build)
```

## После изменений в ядре

```sh
./scripts/build-sim-wasm.sh   # из корня репозитория
npm run build --prefix web
```

CI всегда пересобирает `wasmData.ts` из исходников ядра, поэтому расхождение
исходника и base64 ловится автоматически.
