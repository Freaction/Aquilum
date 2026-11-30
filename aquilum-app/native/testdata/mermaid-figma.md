# Образцы под макеты диаграмм

Те же данные, что в макетах Figma (файл Test_1, страница Graph): по ним сверяется вид каждого типа в светлой и тёмной теме. Снимки — `mermaid_snapshots` (`app/tests/snapshots.rs`), номера после двух других корпусов.

```mermaid
xychart-beta
    title "Заметки за год"
    x-axis [Янв, Фев, Мар, Апр, Май, Июн, Июл, Авг, Сен, Окт, Ноя, Дек]
    y-axis 0 --> 50
    line "Создано" [12, 18, 15, 26, 22, 31, 28, 35, 30, 42, 38, 46]
    line "Изменено" [8, 10, 14, 12, 19, 17, 24, 21, 27, 25, 33, 30]
```

```mermaid
xychart-beta
    title "Слов в день"
    x-axis [Пн, Вт, Ср, Чт, Пт, Сб, Вс]
    y-axis 0 --> 2500
    bar [1200, 1850, 900, 2400, 1700, 600, 1300]
```

```mermaid
pie title Заметки по папкам
    "Работа" : 42
    "Книги" : 27
    "Идеи" : 18
    "Дневник" : 13
```

```mermaid
treemap-beta
"Работа"
    "Проекты": 120
    "Встречи": 80
    "Отчёты": 45
"Книги"
    "Прочитано": 90
    "Хочу": 50
    "Читаю": 30
"Дневник"
    "2025": 70
    "2026": 40
"Идеи"
    "Черновики": 38
    "Темы": 22
"Вложения"
    "Картинки": 35
    "PDF": 20
```

```mermaid
radar-beta
  title Aquilum и Obsidian
  axis s["Скорость"], m["Память"], p["Поиск"], y["Синхронизация"], e["Редактор"]
  curve a["Aquilum"]{90, 85, 80, 70, 95}
  curve o["Obsidian"]{60, 55, 75, 60, 95}
  max 100
```

```mermaid
sankey-beta
Входящие,Работа,25
Входящие,Идеи,10
Входящие,Чтение,5
Веб,Идеи,15
Веб,Работа,10
Книги,Чтение,20
Книги,Работа,10
Книги,Идеи,5
Работа,Проекты,40
Работа,Архив,5
Идеи,Проекты,15
Идеи,Архив,15
Чтение,Архив,25
```

```mermaid
quadrantChart
    title Заметки: важность и срочность
    x-axis Не срочно --> Срочно
    y-axis Не важно --> Важно
    quadrant-1 Сделать сейчас
    quadrant-2 Запланировать
    quadrant-3 Отложить
    quadrant-4 Поручить
    Статья: [0.3, 0.8]
    Рефакторинг: [0.2, 0.6]
    Отчёт: [0.75, 0.9]
    Созвон: [0.65, 0.65]
    Книга: [0.25, 0.25]
    Билеты: [0.6, 0.4]
    Почта: [0.8, 0.3]
```

```mermaid
flowchart TD
    A([Открыть Aquilum]) --> B{Заметка есть?}
    B -->|да| C[Открыть]
    B -->|нет| D[Из шаблона]
    C --> E[Писать]
    D --> E
    E --> F([Готово])
```

```mermaid
stateDiagram-v2
    [*] --> Черновик
    Черновик --> Правка: открыть
    Правка --> Сохранение: 2 с
    Сохранение --> Черновик: ошибка
    Сохранение --> Готово: успех
    Готово --> [*]
```

```mermaid
classDiagram
    class Vault {
        +root: Path
        +notes() Vec
        +open(path)
    }
    class Note {
        +title: String
        +path: Path
        +links() Vec
        +save()
    }
    class Graph {
        <<service>>
        +nodes: Vec
        +edges: Vec
    }
    class Tag {
        +name: String
    }
    Vault "1" o-- "*" Note
    Note --> Graph
    Note "*" -- "*" Tag
```

```mermaid
erDiagram
    NOTE ||--o{ NOTE_TAG : имеет
    TAG ||--o{ NOTE_TAG : помечен
    NOTE {
        id PK
        title text
        folder FK
        modified date
    }
    NOTE_TAG {
        note FK
        tag FK
    }
    TAG {
        id PK
        name text
        color text
    }
```

```mermaid
mindmap
  root((Aquilum))
    Редактор
      Таблицы
      Mermaid
      Формулы
    Синхронизация
      Dropbox
      WebDAV
    Граф
      Свечение
      Время
    Читалка
      EPUB
      PDF
      FB2
```

```mermaid
gitGraph
    commit
    commit
    branch design
    commit
    commit
    branch graph
    commit
    commit
    checkout main
    merge graph
    checkout design
    merge main
    commit
    checkout graph
    commit
    checkout main
    merge graph tag: "v0.4"
    commit
```

```mermaid
gantt
    title Выпуск 0.4
    dateFormat YYYY-MM-DD
    section Дизайн
    Макеты графиков :done, a1, 2026-11-01, 7d
    Граф :active, a2, 2026-11-05, 9d
    section Код
    Рендер диаграмм :b1, 2026-11-10, 12d
    Граф свечение :crit, b2, 2026-11-14, 9d
    Анимации :b3, 2026-11-20, 8d
    section Выпуск
    Проверки :c1, 2026-11-26, 5d
    Выпуск 0.4 :milestone, c2, 2026-12-01, 0d
```

```mermaid
timeline
    title История Aquilum
    Сен 2026 : Первый коммит
    Окт 2026 : Нативная версия : Android
    Ноя 2026 : Mermaid : Диктовка
```

```mermaid
journey
    title Путь новой заметки
    section Найти
      Открыть базу: 5: Я
      Поиск: 4: Я
    section Записать
      Набор текста: 5: Я
      Таблица: 2: Я
    section Связать
      Ссылка: 3: Я
      Граф: 5: Я
```

```mermaid
packet-beta
    title Заголовок TCP
    0-15: "Порт источника"
    16-31: "Порт назначения"
    32-63: "Номер последовательности"
    64-67: "Смещ."
    68-73: "Резерв"
    74-79: "Флаги"
    80-95: "Окно"
```

```mermaid
block-beta
    columns 3
    Редактор space Ядро
    space:3
    Граф Поиск Синхронизация
    Редактор --> Ядро
    Ядро --> Граф
    Ядро --> Поиск
    Ядро --> Синхронизация
```

```mermaid
requirementDiagram
    performanceRequirement smooth {
        id: 1
        text: Плавность 120 к/с
        risk: high
        verifymethod: test
    }
    requirement anim {
        id: 2
        text: Анимации по настройке
        risk: medium
        verifymethod: inspection
    }
    element raster {
        type: module
    }
    element frametest {
        type: test
    }
    raster - satisfies -> smooth
    frametest - verifies -> smooth
    anim - derives -> smooth
```

```mermaid
C4Context
    title Контекст: Aquilum
    Person(user, "Пользователь", "Пишет заметки")
    System(app, "Aquilum", "Редактор и граф")
    System_Ext(cloud, "Облако", "Dropbox, WebDAV")
    System_Ext(ai, "Помощник", "MCP")
    Rel(user, app, "Пишет")
    Rel(app, cloud, "Синхронизирует")
    Rel(ai, app, "Читает базу")
```

```mermaid
architecture-beta
    group local(cloud)[Компьютер]
    service editor(server)[Редактор] in local
    service index(database)[Индекс] in local
    service files(disk)[Файлы] in local
    service sync(internet)[Облако]
    editor:R --> L:index
    editor:B --> T:files
    files:R --> L:sync
```

```mermaid
sequenceDiagram
    participant U as Пользователь
    participant E as Редактор
    participant D as Диск
    participant C as Облако
    U->>E: Набор текста
    E->>D: Запись через 2 с
    alt синхронизация включена
        D->>C: Отправка
        C-->>D: Готово
    end
    Note over E,D: Без копий заметки
```

```mermaid
zenuml
    title Открытие заметки
    Editor.open(path) {
        Index.find(path)
        Disk.read(path) {
            return text
        }
    }
```

```mermaid
kanban
  todo[Сделать]
    a[Тултипы графиков]@{ ticket: дизайн, priority: 'High' }
    b[Анимация частиц]@{ ticket: граф, priority: 'Low' }
  doing[В работе]
    c[Рендер диаграмм]@{ ticket: код, priority: 'Very High' }
    d[Свечение узлов]@{ ticket: граф, priority: 'High' }
    e[Тёмная тема]@{ ticket: дизайн, priority: 'Low' }
  done[Готово]
    f[Команды через /]@{ ticket: код }
    g[Макеты в Figma]@{ ticket: дизайн }
```
