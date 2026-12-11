# masonry (xilem 271a27a) для Aquilum

Копия `masonry` той же ревизии xilem, что и `masonry_core`, переведённая на parley 0.12. Основная ветка xilem пока на parley 0.8, а Aquilum нужен parley 0.12.

- Оставлены только контейнеры, которыми собирается интерфейс Aquilum: `Flex`, `SizedBox`, `IndexedStack`, `ZStack`, их свойства `Gap`, `ContentColor`, `CaretColor`, `SelectionColor` и типы выравнивания. Кнопки, поля ввода, прокрутка, подписи, подсказки, меню, картинки и остальные виджеты у Aquilum свои, поэтому из копии удалены (2026-12-11) вместе с темой по умолчанию, слоями подсказок и меню, документацией и зависимостями resvg и understory_virtual_list.
- Без тестов и скриншотов upstream.

Убрать копию, когда xilem перейдёт на parley 0.12.
