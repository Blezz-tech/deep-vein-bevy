// Текстуры зданий: kind → URL картинки (дизельпанк-машины).
// Загружаются через Vite (в сборке встрояются singlefile, в dev — отдаются сервером).
export const TEX_URL: Record<number, string> = {
  0: new URL('../../assets/tex_core.png', import.meta.url).href,
  1: new URL('../../assets/tex_drill.png', import.meta.url).href,
  2: new URL('../../assets/tex_smelter.png', import.meta.url).href,
  3: new URL('../../assets/tex_electronics.png', import.meta.url).href,
  4: new URL('../../assets/tex_chassis.png', import.meta.url).href,
  5: new URL('../../assets/tex_armory.png', import.meta.url).href,
  6: new URL('../../assets/tex_assembly.png', import.meta.url).href,
  8: new URL('../../assets/tex_coalgen.png', import.meta.url).href,
  9: new URL('../../assets/tex_geothermal.png', import.meta.url).href,
  10: new URL('../../assets/tex_fusion.png', import.meta.url).href,
  11: new URL('../../assets/tex_pylon1.png', import.meta.url).href,
  12: new URL('../../assets/tex_pylon2.png', import.meta.url).href,
  13: new URL('../../assets/tex_substation.png', import.meta.url).href,
  14: new URL('../../assets/tex_lamp.png', import.meta.url).href,
  15: new URL('../../assets/tex_floodlight.png', import.meta.url).href,
  16: new URL('../../assets/tex_turret.png', import.meta.url).href,
  17: new URL('../../assets/tex_flamer.png', import.meta.url).href,
  18: new URL('../../assets/tex_bulkhead.png', import.meta.url).href,
  19: new URL('../../assets/tex_storage.png', import.meta.url).href,
  23: new URL('../../assets/tex_router.png', import.meta.url).href,
};

export function texUrl(kind: number) { return TEX_URL[kind]; }
