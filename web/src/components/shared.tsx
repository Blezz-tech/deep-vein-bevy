// Общее для экранов: счёт, зал славы, фазы, раскладка склада, тон тостов.
export interface Score { name: string; score: number; win: boolean; time: number; diff: number; date: number }
export const SK = 'dvl_scores_v1';
export const loadScores = (): Score[] => { try { return JSON.parse(localStorage.getItem(SK) || '[]'); } catch { return []; } };
export const fmt = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
export const PHASES = ['Проходка', 'Разведка глубин', 'Война в тенях', 'Штурм Ядра'];
export const DIFFS = [{ n: 'Рекрут', d: 'Враг медлит и бьёт реже' }, { n: 'Ветеран', d: 'Честная война по документу' }, { n: 'Генерал', d: 'Первый удар на 4-й минуте' }];
export const STOCK = [5, 7, 6, 8, 9, 10, 1, 3, 4, 11, 12];
export const toastKind = (t: string) => /Потеряно|Прорыв|перерезана|выслал|Гнездо|Перегорел|ударн/.test(t) ? 'bad' : /Обнаружено|Исследовано|готов|развёрнута|сохранена|проложена|уничтожен/.test(t) ? 'good' : /нужно|Нет|нельзя|Не хватает|Максимум|Очередь/i.test(t) ? 'warn' : 'info';
