// Текстуры зданий: kind → URL картинки (дизельпанк-машины).
// Загружаются через Vite (в сборке встрояются singlefile, в dev — отдаются сервером).
export const TEX_URL: Record<number, string> = {
  0: new URL('../../assets/tex_core.png', import.meta.url).href,
  1: new URL('../../assets/tex_drill.png', import.meta.url).href,
  2: new URL('../../assets/tex_smelter.png', import.meta.url).href,
  3: new URL('../../assets/tex_electronics.png', import.meta.url).href,
  4: new URL('../../assets/tex_chassis.png', import.meta.url).href,
  5: new URL('../../assets/tex_armory.png', import.meta.url).href,
  8: new URL('../../assets/tex_coalgen.png', import.meta.url).href,
  16: new URL('../../assets/tex_turret.png', import.meta.url).href,
  19: new URL('../../assets/tex_storage.png', import.meta.url).href,
  23: new URL('../../assets/tex_router.png', import.meta.url).href,
};

export function texUrl(kind: number) { return TEX_URL[kind]; }
