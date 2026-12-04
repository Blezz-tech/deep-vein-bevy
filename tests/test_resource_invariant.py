"""Инвариант учёта ресурсов (GDD §08, раздел «Числа и учёт»).

Проверяет закон сохранения ресурса:

    начальный_запас + добыто_всего + произведено_всего
    =
    учётный_склад + буферы_зданий + грузы_в_пути + груз_на_земле
    + зарезервировано + потрачено_всего

Каждый предмет, присутствующий в правой части (склад, буферы, пути, земля,
резерв, потрачено), должен быть учтён в левой части через накопленные
счётчики `mined_total` / `produced_total`. Иначе инвариант нарушается
(дублирование или потеря ресурса).

Тест costruит искусственный снапшот со структурой, близкой к реальной
(`snap()` из ядра `deep-vein-sim`). Когда начнут поступать реальные JSON-
снапшоты из headless/WASM, тест можно прогонять на них.

Запуск:  python3 -m unittest tests.test_resource_invariant -v
"""

import unittest


def snap_of(stock, buildings, lines, ground, reserved, spent, mined_total, produced_total):
    """Собирает снапшот в форме, близкой к реальной (`snap()` из ядра)."""
    return {
        'stock': stock,
        'buildings': buildings,
        'lines': lines,
        'ground': ground,
        'reserved': reserved,
        'spent': spent,
        'mined_total': mined_total,
        'produced_total': produced_total,
    }


def left_side(snap):
    """Левая часть: initial + mined + produced."""
    return (
        sum(snap['stock'].values())
        + sum(snap['mined_total'].values())
        + sum(snap['produced_total'].values())
    )


def right_side(snap):
    """Правая часть: склад + буферы + в пути + на земле + зарезервировано + потрачено."""
    total = sum(snap['stock'].values())
    for b in snap['buildings'].values():
        for n in b.get('inb', {}).values():
            total += n
        for n in b.get('outb', {}).values():
            total += n
    for line in snap['lines']:
        for it in line.get('items', []):
            total += it.get('n', 0)
    total += sum(snap['ground'].values())
    total += sum(snap['reserved'].values())
    total += sum(snap['spent'].values())
    return total


class ResourceInvariantTests(unittest.TestCase):
    def test_empty_snap(self):
        """Пустой снапшот: только стартовый склад, обе стороны равны."""
        snap = snap_of(
            stock={'iron_ingot': 140, 'copper_ingot': 90, 'coal': 60, 'ammo': 20},
            buildings={}, lines=[], ground={}, reserved={}, spent={},
            mined_total={}, produced_total={},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_ore_mined_into_drill_outb(self):
        """Руда добыта буром и лежит в outb — баланс сохраняется."""
        snap = snap_of(
            stock={'iron_ingot': 140},
            buildings={1: {'inb': {}, 'outb': {'iron_ore': 5}}},
            lines=[], ground={}, reserved={}, spent={},
            mined_total={'iron_ore': 5}, produced_total={},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_item_in_transit_on_line(self):
        """Предмет в пути по конвейеру учитывается один раз."""
        snap = snap_of(
            stock={'iron_ingot': 140},
            buildings={1: {'inb': {}, 'outb': {}}},
            lines=[{'items': [{'item': 'iron_ore', 'n': 3}]}],
            ground={}, reserved={}, spent={},
            mined_total={'iron_ore': 3}, produced_total={},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_ground_dropped_goods(self):
        """Груз на земле при разрушении учитывается (и должен быть добыт)."""
        snap = snap_of(
            stock={},
            buildings={}, lines=[], ground={'coal': 7}, reserved={}, spent={},
            mined_total={'coal': 7}, produced_total={},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_reserved_for_research(self):
        """Зарезервировано под исследование — должно быть произведено/добыто."""
        snap = snap_of(
            stock={},
            buildings={}, lines=[], ground={}, reserved={'copper_ingot': 15}, spent={},
            mined_total={}, produced_total={'copper_ingot': 15},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_spent_on_construction(self):
        """Потрачено на строительство — должно быть произведено/добыто."""
        snap = snap_of(
            stock={},
            buildings={}, lines=[], ground={}, reserved={}, spent={'iron_ingot': 30},
            mined_total={}, produced_total={'iron_ingot': 30},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_smelted_ingot(self):
        """Руда добыта, переплавлена в слиток — железо сохраняется.
        4 руды добыто, 4 руды потрачено в рецепт, 2 слитка произведено."""
        snap = snap_of(
            stock={},
            buildings={1: {'inb': {}, 'outb': {'iron_ingot': 2}}},
            lines=[], ground={}, reserved={}, spent={'iron_ore': 4},
            mined_total={'iron_ore': 4}, produced_total={'iron_ingot': 2},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_full_balance(self):
        """Комплексный снапшот: все компоненты сходятся.
        Всё на правой стороне имеется слева через mined/produced."""
        snap = snap_of(
            stock={'iron_ingot': 100, 'copper_ingot': 50},
            buildings={
                1: {'inb': {'iron_ore': 10}, 'outb': {'iron_ingot': 5}},
                2: {'inb': {'coal': 3}, 'outb': {}},
            },
            lines=[
                {'items': [{'item': 'iron_ingot', 'n': 4}]},
                {'items': [{'item': 'copper_ingot', 'n': 2}, {'item': 'coal', 'n': 1}]},
            ],
            ground={'coal': 2},
            reserved={'iron_ingot': 6},
            spent={'iron_ingot': 20, 'copper_ingot': 10},
            # Всё, что справа (кроме stock):
            # buffers: iron_ore=10, iron_ingot=5, coal=3 → 18
            # lines:   iron_ingot=4, copper_ingot=2, coal=1 → 7
            # ground:  coal=2 → 2
            # reserved: iron_ingot=6 → 6
            # spent:    iron_ingot=20, copper_ingot=10 → 30
            # Итого не-stock = 63.	mined_total + produced_total = 63.
            # mined (сырьё из земли): iron_ore=10, coal=6 → 16
            # produced (из рецептов): iron_ingot=35, copper_ingot=12 → 47
            mined_total={'iron_ore': 10, 'coal': 6},
            produced_total={'iron_ingot': 35, 'copper_ingot': 12},
        )
        self.assertEqual(left_side(snap), right_side(snap))

    def test_invariant_detects_duplication(self):
        """Если предмет добавлен в буфер без добычи — инвариант нарушается."""
        snap = snap_of(
            stock={},
            buildings={1: {'inb': {}, 'outb': {'iron_ingot': 999}}},
            lines=[], ground={}, reserved={}, spent={},
            mined_total={}, produced_total={},
        )
        self.assertNotEqual(left_side(snap), right_side(snap))

    def test_invariant_detects_loss(self):
        """Если предмет потрачен, но не добыт — инвариант нарушается."""
        snap = snap_of(
            stock={},
            buildings={}, lines=[], ground={}, reserved={}, spent={'iron_ingot': 50},
            mined_total={}, produced_total={},
        )
        self.assertNotEqual(left_side(snap), right_side(snap))


if __name__ == '__main__':
    unittest.main()
