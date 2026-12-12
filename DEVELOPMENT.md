# Aquilum

**Aquilum** — сверхбыстрый локальный (local-first) редактор персональной и командной базы знаний. Интерфейс нативный: **Rust**, **Masonry**, **winit** и **vello_cpu**, без WebView.

Приложение создано для тех, кто ценит максимальную производительность, приватность и удобство работы с мыслями, текстами и проектами.

- **Данные принадлежат вам**: заметки хранятся в обычных `.md` файлах на вашем диске в любой удобной папке.
- **Локальная скорость**: поисковый движок, аналитика и кэширование реализованы на **Rust** с локальной базой данных SQLite.
- **Без обязательного облака**: работает полностью офлайн без подписок и телеметрии, синхронизация с облаком включается по желанию.

---

## Стек

| Слой | Технологии |
| --- | --- |
| Язык | **Rust** (edition 2024) |
| Окно и ввод | **winit 0.31** (свой хост, без `masonry_winit`), DirectManipulation для тачпада на Windows |
| Интерфейс | **Masonry** (виджеты Xilem) — форк `masonry_core` в `aquilum-app/native/vendor/` |
| Текст | **Parley** (раскладка), **harfrust** (шейпинг), **skrifa** (шрифты), шрифты iA Writer встроены |
| Отрисовка | **vello_cpu** на процессоре (SSE4.2), форк в `vendor/` вместе с **glifo** (атлас глифов); свой учёт повреждённых областей, слои и штампы |
| Вывод кадра | Windows: цепочка обмена **DXGI** (flip, WARP), остальные ОС: **softbuffer** |
| Редактор | свой: Markdown с live preview, абзацы раскладываются только у видимой области, оценочные высоты и якорь прокрутки как в CodeMirror 6, разбор разметки только вокруг правки |
| Хранение и ядро | `aquilum-app/core`: **SQLite** (rusqlite), **tantivy** (полнотекстовый поиск), **notify** (слежение за файлами), MCP-сервер |
| Картинки | **image** (PNG, JPEG, WebP, GIF, BMP); PNG и JPEG декодируются сразу под размер показа (`png`, `jpeg-decoder`) |
| Экспорт PDF | **krilla** |
| Сеть | **ureq** + **rustls** (обновления, загрузка картинок, заголовки ссылок) |
| Установщики | **cargo-packager** (NSIS, `.app`, DMG, AppImage) и **nfpm** (deb, rpm) |

---

## Быстрый старт

### Требования
- **Rust**: актуальная стабильная версия (`rustup update stable`)
- **Visual Studio Build Tools** (для Windows): компонент C++ x64/x86 build tools
- **Node.js** v20+ — только ради `npm run dev` (пересборка на лету); без него то же делает `aquilum-app\native\watch.bat`

### Запуск для разработки

```powershell
cd aquilum-app
npm run dev
```

Собирает, открывает окно и перезапускает его после каждой правки кода, ядра, стилей или переводов. Каталог данных тот же, что у установленного приложения. В окне F12 включает подсветку перерисовки (в релизе её нет).

`aquilum-app\native\run.bat` собирает release и открывает окно с обычными данными.

---

## Проверки

```powershell
cd aquilum-app
cargo test --workspace
```

---

## Сборка релиза

Все пакеты собирает workflow `Release` в публичном репозитории (Actions → Release, запуск руками):

- Windows — установщики NSIS `Aquilum_<версия>_x64-setup.exe` и `Aquilum_<версия>_arm64-setup.exe` (Windows на ARM);
- macOS — DMG и архивы `.app.tar.gz` для автообновления (Apple Silicon и Intel);
- Linux — AppImage, `.deb` и `.rpm`;
- `latest.json` для автообновления, все файлы подписаны тем же ключом minisign.

Упаковка — [cargo-packager](https://github.com/crabnebula-dev/cargo-packager) (`[package.metadata.packager]` в `aquilum-app/native/Cargo.toml`) и [nfpm](https://nfpm.goreleaser.com) (`aquilum-app/native/packaging/nfpm.yaml`). Установщик ставится поверх прежней версии на Tauri. Перед выгрузкой каждый пакет ставится и запускается на чистой машине; локальная сборка установщика Windows описана в `aquilum-app/README.md`.

---

## Автор
- **Разработчик**: Dmitriy Chaplinskiy
- **Telegram**: [@dmitriy_yiu](https://t.me/dmitriy_yiu)
- **Лицензия**: [GNU AGPL-3.0-only](LICENSE). © 2026 Dmitriy Chaplinskiy. Публичная страница, исходники и релизы: [Freaction/Aquilum](https://github.com/Freaction/Aquilum).
