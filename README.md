<p align="center">
  <img src="Aquilum-logo.png" alt="Aquilum" width="112">
</p>

<h1 align="center">Aquilum</h1>

<p align="center">
  A fast, local-first knowledge base for Windows, macOS, Linux and Android.<br>
  Plain Markdown on your disk, a focused editor, instant search, links, queries and a built-in book reader.
</p>

<p align="center">
  <a href="#installation">Installation</a> · <a href="https://github.com/Freaction/Aquilum/releases">All releases</a> · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <a href="https://github.com/Freaction/Aquilum/stargazers"><img src="https://img.shields.io/github/stars/Freaction/Aquilum?style=flat-square&logo=github&label=Stars&color=f5c518" alt="GitHub stars"></a>
  <a href="https://github.com/Freaction/Aquilum/releases/latest"><img src="https://img.shields.io/github/v/release/Freaction/Aquilum?style=flat-square&label=Release&color=8b5cf6" alt="Latest release"></a>
  <a href="https://t.me/dmitriy_yiu"><img src="https://img.shields.io/badge/Telegram-@dmitriy__yiu-26A5E4?style=flat-square&logo=telegram&logoColor=white" alt="Telegram"></a>
</p>

<p align="center">
  If Aquilum is useful to you, please ⭐ star the repository.
</p>

---

<h3 align="center">Download</h3>

<p align="center">
  <a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_x64-setup.exe"><img src="https://img.shields.io/badge/Windows_x64-0078D4?style=for-the-badge&logo=data:image%2Fsvg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMS40djExLjRIMHpNMTIuNiAwSDI0djExLjRIMTIuNnpNMCAxMi42aDExLjRWMjRIMHpNMTIuNiAxMi42SDI0VjI0SDEyLjZ6Ii8%2BPC9zdmc%2B" alt="Windows x64"></a>
  <a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_arm64-setup.exe"><img src="https://img.shields.io/badge/Windows_ARM64-0078D4?style=for-the-badge&logo=data:image%2Fsvg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMS40djExLjRIMHpNMTIuNiAwSDI0djExLjRIMTIuNnpNMCAxMi42aDExLjRWMjRIMHpNMTIuNiAxMi42SDI0VjI0SDEyLjZ6Ii8%2BPC9zdmc%2B" alt="Windows ARM64"></a>
  <br>
<a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_aarch64.dmg"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/badge/macOS_Apple_Silicon-FFFFFF?style=for-the-badge&logo=apple&logoColor=black"><img src="https://img.shields.io/badge/macOS_Apple_Silicon-000000?style=for-the-badge&logo=apple&logoColor=white" alt="macOS Apple Silicon"></picture></a>
  <a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_x64.dmg"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/badge/macOS_Intel-FFFFFF?style=for-the-badge&logo=apple&logoColor=black"><img src="https://img.shields.io/badge/macOS_Intel-000000?style=for-the-badge&logo=apple&logoColor=white" alt="macOS Intel"></picture></a>
  <br>
<a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_amd64.AppImage"><img src="https://img.shields.io/badge/Linux_AppImage-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux AppImage"></a>
  <a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_amd64.deb"><img src="https://img.shields.io/badge/Linux_.deb-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux .deb"></a>
  <a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum-0.4.10-1.x86_64.rpm"><img src="https://img.shields.io/badge/Linux_.rpm-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux .rpm"></a>
  <br>
<a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_arm64.apk"><img src="https://img.shields.io/badge/Android_arm64-073042?style=for-the-badge&logo=android&logoColor=3DDC84" alt="Android arm64"></a>
  <a href="https://github.com/Freaction/Aquilum/releases/download/v0.4.10/Aquilum_0.4.10_armv7.apk"><img src="https://img.shields.io/badge/Android_armv7-073042?style=for-the-badge&logo=android&logoColor=3DDC84" alt="Android armv7"></a>
</p>

<p align="center">
  Version 0.4.10. Pick x64 for most PCs and ARM64 for Snapdragon laptops, Apple Silicon for Macs with M1 or newer, armv7 only for old 32-bit phones.
</p>

---

## Your knowledge stays yours

Aquilum opens a folder you choose and works directly with the `.md` files inside it. There is no required account, proprietary note format, or cloud database. Notes and attachments remain usable in other tools, and you can back them up or synchronize them with any service you trust.

The desktop interface is native: it is written in Rust on Masonry, winit and vello_cpu, without a WebView, and disk access, indexing, search, and queries run in Rust too. The result is a responsive workspace that keeps its source of truth on your computer.

## A tour of Aquilum

### 1. Return to the same workspace

Aquilum restores the working context around your notes, not just the last open file. Reorderable tabs, back and forward navigation, and the document tree let you move between several lines of thought without losing your place. You can choose any note as the vault home page and turn it into a dashboard that mixes ordinary Markdown with live `TABLE`, `LIST`, and `TASK` queries.

The history panel, opened from the toolbar at the top right, records how a note changed and where each edit came from. You can inspect a visual diff, create named versions at meaningful milestones, restore a complete earlier version, or reverse one selected change. This history complements the files on disk: the current document is still an ordinary `.md` file that remains usable outside Aquilum.

![Aquilum home page with live queries](screenshots/home-dashboard.jpg)

### 2. Search the entire vault while you type

Global search is backed by a local full-text index and returns matching notes as you type. Every result includes surrounding text, so you can judge a match before opening it; keyboard navigation makes it practical to move through a long result list quickly. Search indexes are maintained separately for each vault and updated when files change, including changes made by another editor. The vault manager shown beside the search lets you switch between vaults, open an existing folder, or create a new vault.

![Full-text search and the vault manager in Aquilum](screenshots/global-search.jpg)

For a narrower task, search inside the current note highlights matches without leaving the editor. Aquilum also indexes typed frontmatter fields, which lets live queries filter and organize notes by structured metadata rather than text alone.

### 3. Explore links as a knowledge graph

The graph turns wiki links between notes into a navigable map. Pan and zoom across the whole vault, select a node to highlight its neighborhood, and open a note directly from the visualization. Controls for link distance, node size, labels, colors, and date ranges help reduce visual noise when the vault becomes large.

The graph is part of the same navigation system as backlinks, outgoing links, and related-note suggestions. It therefore works both as a broad overview and as a way to answer a focused question: what supports this note, where does it lead, and which nearby ideas have not yet been connected explicitly?

![Interactive knowledge graph in Aquilum](screenshots/graph-overview.jpg)

### 4. Write with live Markdown preview

The editor renders headings, emphasis, links, lists, callouts, code, and embedded content close to their final appearance while you write. Markdown markers are hidden only where that improves readability and reappear when the caret enters the corresponding construct, so the source never becomes inaccessible. A document outline provides quick navigation through long notes, while link completion helps connect the current paragraph to existing material.

The result remains portable Markdown on disk. Nested lists, both numbered-list styles, empty list items, tasks, fenced blocks, frontmatter, and wiki links are preserved as text rather than converted into a private document format. Page covers and book callouts add richer presentation without changing that ownership model.

![Rich Markdown editing with lists, callouts, and embedded content](screenshots/rich-editor.jpg)

### 5. Draw diagrams with Mermaid

A fenced `mermaid` block becomes a diagram right inside the note. All 23 Mermaid diagram types are supported: flowcharts, sequence, class, state, and ER diagrams, as well as mind maps, Gantt charts, timelines, Git graphs, Kanban boards, and charts. Diagrams use the colors of the current theme in light, dark, and night modes, and labels can contain `$$…$$` formulas.

Each arrow is a single smooth curve that leaves a block perpendicular to its side. When an arrow would cross another block, the blocks move apart instead of the arrow bending around them. A click anywhere on a diagram opens its source, and a click outside shows the drawing again. Every diagram type is collected in the [test note](#try-every-feature-in-one-note).

![A Mermaid flowchart drawn inside a note](screenshots/mermaid-diagram.jpg)

### 6. Manage tasks without a separate task database

Tasks remain ordinary Markdown checkboxes in the notes where they belong, but behave like interactive controls in the editor. You can complete an item in place, keep project context around it, and use metadata to distinguish areas, statuses, or dates without copying the task into another system.

A live `TASK` query can collect matching items from many notes into one dashboard. Completing an item in the query result updates the original source note, so the rollup and the underlying project page cannot silently drift apart.

![Interactive tasks and project rollups in Aquilum](screenshots/tasks.jpg)

### 7. Edit structured tables visually

Tables stay readable as Markdown but gain spreadsheet-like interaction where it matters. You can resize columns, select a rectangular range, merge cells, and move rows or columns from visual controls instead of manually repairing separators after every change. Keyboard navigation keeps editing efficient when a table contains many fields.

The editor keeps the visual grid and Markdown source synchronized. That means the table can still be read and versioned as text, while Aquilum handles the error-prone structural edits for you.

![A structured Markdown table in Aquilum](screenshots/tables.jpg)

### 8. Keep media, references, and context together

Paste an image from the clipboard or import an image or video file and Aquilum stores it as a local attachment in the vault. Images can be cropped inside the editor, so preparing a diagram, scan, or illustration does not require a separate round trip through another application. PDFs and other source files can live beside the notes that interpret them.

The link panels on the right show both directions of context: outgoing links reveal what the note cites, while backlinks reveal which other notes depend on it. Related-note suggestions help surface nearby material even before you add an explicit link. Together, media and links make a note a working research surface rather than an isolated page.

![A book note with a cover and the backlinks panel in Aquilum](screenshots/media-backlinks.jpg)

### 9. Build a local book library

Add EPUB, MOBI, AZW3, and FB2 books without moving reading into a separate cloud service. The library presents covers, authors, formats, and reading progress in one place, while the original book files remain in the vault. Opening a title resumes the saved position, making the library useful for both reference works and long-form reading.

![Book library with reading progress](screenshots/book-library.jpg)

### 10. Read and collect passages without leaving the vault

The built-in reader provides a focused two-column layout and controls for typeface, text size, line height, content width, alignment, and hyphenation. Reading position and progress stay synchronized with the library, so closing the book does not lose your place.

Selected passages can be saved as quotes in the corresponding book note. From there they become ordinary knowledge-base material: you can annotate them, link them to ideas and projects, find them through search, and include them in queries.

![Two-column book reader in Aquilum](screenshots/book-reader.jpg)

### 11. Reuse structure with templates and metadata

Templates turn recurring note structures into a repeatable workflow. Search for a template, apply it to the current note, or create a new document from it; date and time placeholders are resolved when the template is used. Starter templates cover ordinary notes and books, while your own templates can represent meetings, research sources, people, projects, or any other repeated format.

The book example shows YAML frontmatter as editable fields rather than an opaque block: cover, author, status, dates, rating, tags, and source file remain structured and searchable. Because the metadata is still stored in the Markdown file, other tools can read it and Aquilum's queries can use it immediately.

![Book note template with structured metadata](screenshots/book-template.jpg)

### 12. Adapt the interface to your way of working

Appearance settings cover the whole working environment rather than a single editor theme. Choose a light, dark, or night theme (or follow the system), the interface language, accent color, UI scale, editor and reader fonts, line height, and content width. You can also choose the home note and tune reading separately from writing, so a dense research workspace and a calm book layout do not have to share the same typography.

![Aquilum interface and appearance settings](screenshots/appearance-settings.jpg)

### 13. Recover deleted notes and folders

Deleting content does not immediately erase it. Notes and whole folders move to Aquilum's trash, where you can see what was removed and restore it to its previous location. The retention period is configurable, so temporary cleanup and long-term safety can be balanced for the size of your vault.

Trash is one layer of a broader recovery model. Note history handles edits inside a document, while external-change detection protects work made by another editor or an AI agent; if competing changes cannot be merged safely, Aquilum preserves the disputed material in a conflict copy instead of silently discarding it.

![Trash with restorable notes and folders](screenshots/trash-restore.jpg)

### 14. Take the same vault to your phone

The Android app is the same Aquilum, not a separate companion. Notes, live queries, and covers look the way they do on the desktop. On a narrow screen the tab strip becomes a tab picker, and the file tree and the side panels open from the buttons on either side of it. The screenshot shows one vault on a laptop and on a phone: the home page with today's date and progress bars on the desktop, and a note with nested quotes on Android.

Vaults live in the app's own folder, so file managers and sync tools can see them. Installation steps are in [Installation](#installation).

![Aquilum on a laptop and an Android phone](screenshots/android-home.jpg)

## Feature overview

### Writing and organization

- Native editor with live Markdown preview and document outline.
- Reorderable tabs, restored workspace sessions, and back and forward navigation.
- A file tree for creating folders, renaming, moving, duplicating, and safely deleting notes.
- YAML frontmatter presented as editable fields, plus quick insertion of a metadata starter block.
- Searchable templates that can be applied to the open note or used for a new one, with date and time placeholders and starter note and book templates.
- Images and videos pasted or imported into local attachments, with image cropping inside the editor.
- Multiple independent vaults, each with its own index.
- Note history with edit sources, visual diffs, named versions, full-version restore, and reversal of an individual change.
- Trash with configurable retention and restoration of notes and folders to their previous location.
- External changes are detected and merged safely; when an unambiguous merge is impossible, Aquilum preserves the disputed content in a conflict copy.

### Search and discovery

- Full-text vault search powered by Tantivy, with results while you type.
- Search inside the current note with highlighted matches.
- Typed metadata in the index for fast structured filtering.
- Backlinks, outgoing links, graph navigation, and related-note suggestions.
- Source analysis with Wikipedia discovery, candidate selection, and saving results into a note.
- Keyboard shortcuts for creating notes, global search, result navigation, and opening content in a new pane.

### Local-first collaboration with agents

Aquilum exposes an optional local MCP server. Compatible AI tools can search and read content, create or precisely edit notes, and work with links, metadata, version history, and trash. An agent can access another connected vault in the background without switching the user's active window or tabs. Documents use a Yjs CRDT model: changes are applied as small edits instead of replacing the entire note, allowing your typing and an agent's work to merge safely. The Markdown file on disk remains the durable source of truth.

### Export and portability

- Export a note to an A4 PDF using its rendered appearance.
- Keep ordinary Markdown and attachments in ordinary folders.
- Use your existing backup, version-control, or synchronization workflow.

## Installation

1. Open the [latest release](https://github.com/Freaction/Aquilum/releases/latest).
2. Download `Aquilum_<version>_x64-setup.exe`, or `Aquilum_<version>_arm64-setup.exe` for Windows on ARM (Snapdragon and other ARM laptops).
3. Run the installer and choose a new or existing folder for your vault.

Aquilum installs for the current user and does not require administrator rights. The installer is not currently signed with a Windows code-signing certificate, so SmartScreen may show a warning. Choose **More info → Run anyway** if you downloaded it from this repository.

### macOS (Apple Silicon and Intel)

Download the `.dmg` from the [latest release](https://github.com/Freaction/Aquilum/releases/latest), or install it from Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/Freaction/Aquilum/main/scripts/install.sh | bash
```

To remove the app:

```sh
curl -fsSL https://raw.githubusercontent.com/Freaction/Aquilum/main/scripts/uninstall.sh | bash
```

The uninstall script removes `Aquilum.app` from `~/Applications`. Vault folders, Markdown files, and app settings remain untouched.

### Android (6.0 or later, ARM)

1. On the phone, open the [latest release](https://github.com/Freaction/Aquilum/releases/latest) and download `Aquilum_<version>_arm64.apk`. If Android refuses to install it (old devices with a 32-bit system), download `Aquilum_<version>_armv7.apk` instead.
2. Open the downloaded file and allow installing apps from this source when Android asks.

The app keeps its vaults in its own folder (`Android/data/com.dmitriy.aquilum/files`), so they are visible to file managers and sync tools.

### Linux (x86_64)

Download from the [latest release](https://github.com/Freaction/Aquilum/releases/latest):

- `.deb` for Ubuntu 22.04 or later and Debian-based distributions: `sudo apt install ./Aquilum_<version>_amd64.deb`;
- `.rpm` for Fedora and other RPM-based distributions: `sudo dnf install ./Aquilum-<version>-1.x86_64.rpm`;
- AppImage for any distribution: make it executable and run it.

## Try every feature in one note

[`markdown-test.md`](aquilum-app/native/testdata/markdown-test.md) is a single note (in Russian) that contains everything the editor can display: headings, lists and tasks, tables, quotes and callouts, highlighted code, footnotes, wiki links and embeds, formulas, Dataview queries, and all 23 types of Mermaid diagrams. Each release is checked against this note.

1. Open the [raw file](https://raw.githubusercontent.com/Freaction/Aquilum/main/aquilum-app/native/testdata/markdown-test.md) and save it as `markdown-test.md` (Ctrl+S, or ⌘S on macOS).
2. Put the file into your vault, the folder you opened in Aquilum. Any subfolder works too. On Android, the vaults are in `Android/data/com.dmitriy.aquilum/files`.
3. Open the note from the file tree. Click inside a block to see its Markdown source, then click outside it to see the rendered result again.

Some links and embeds point to files that do not exist on purpose, to show how missing notes and images look.

## Updates

Aquilum checks this public repository for updates at launch. When a newer version is available, it can download it, show progress, verify the signed update package, install it, and restart. On Linux the app updates itself only when it runs as an AppImage; `.deb` and `.rpm` installations are updated by installing the new package. On Android a bar at the bottom of the window offers **Update** or **Close**: the update is downloaded, checked against its signature, and handed to the system installer; after **Close** that version can still be installed from **Settings → System**. Without a network connection, the app starts normally and your local vault remains available.

## Requirements

- Windows 10 or Windows 11, 64-bit, on x64 or ARM64.
- macOS 12 or later on Apple Silicon (arm64) or Intel (x86_64).
- Ubuntu 22.04 or later, x86_64, with the GStreamer 1.0 libraries (used for video; present on most desktop installs).
- Android 6.0 or later on an ARM device: 64-bit (arm64-v8a) or 32-bit (armeabi-v7a). On slow 32-bit devices dictation may not keep up with speech.

Aquilum does not use a WebView or a browser engine, so Microsoft Edge WebView2 (Windows) and WebKitGTK (Linux) are not required.

## Privacy and data locations

Your content remains on your computer:

- notes are `.md` files in the vault folder you selected;
- attachments and books live in that vault;
- settings, window state, search indexes, and other rebuildable application data live in Aquilum's application-data directory.

Aquilum has no server of its own, no telemetry, and no ads. The developer does not collect, receive, or share your data. A cloud account is not required.

**Cloud sync** is optional and off until you connect a cloud: Dropbox, Yandex Disk, Mail.ru Cloud, Nextcloud, or another WebDAV server. When it is on:

- notes and attachments go directly between your device and the cloud you chose;
- in Dropbox, Aquilum can access only its own app folder. It also reads the account ID, to recognise the same account when you reconnect, and the storage usage, to warn you when space runs out;
- sign-in details are stored only on your device and are deleted from it when you disconnect the cloud. You can also revoke access in your cloud account settings;
- files already in the cloud stay there until you delete them, and the provider's own privacy policy applies to them.

**Other network access**: checking for and downloading updates, downloading dictation models and spelling dictionaries, loading web images used in your notes, fetching the page title of a link you paste (can be turned off in settings), and retrieving Wikipedia material when you start source analysis. Your notes are not uploaded for any of this. Dictation and spell checking run on your device.

The optional MCP server is local and starts only when enabled. An AI app you connect to it can read and change your notes under that app's own privacy policy.

Questions about privacy: [open an issue](https://github.com/Freaction/Aquilum/issues).

## Feedback

Report bugs and suggest improvements in [Issues](https://github.com/Freaction/Aquilum/issues). Please include the Aquilum version from **Settings → System → About**, what you expected, what happened, and the steps that reproduce it. Screenshots and a small example vault are useful when they do not contain private information. You can also write to the author on [Telegram](https://t.me/dmitriy_yiu).

## Source code and license

This repository contains the Aquilum source code, installers for Windows, macOS, Linux and Android, update manifests, and screenshots. Build instructions are in [DEVELOPMENT.md](DEVELOPMENT.md) (Russian) and [aquilum-app/README.md](aquilum-app/README.md); architecture notes live in [knowledge base](knowledge%20base).

Copyright © 2026 Dmitriy Chaplinskiy.

Aquilum is free software licensed under the [GNU Affero General Public License v3.0 only](LICENSE). You may use, study, modify, and share it, but any distributed version — and any modified version offered to users over a network — must be released under the same license with its complete source code. For use under other terms, such as a commercial license, contact the author.

The name “Aquilum” and its logo identify the original project and are not licensed for use by modified versions.

Dictation relies on third-party components under their own licenses: the [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) engine (Apache-2.0) and ONNX Runtime (MIT), built into the Android app in a trimmed form; the [tinyasr](https://github.com/dkaraush/tinyasr) recognizer (GPL-3.0-or-later, its models trained on YODAS under CC BY 3.0) with [Silero VAD](https://github.com/snakers4/silero-vad) (MIT); the accurate model [GigaAM-v4](https://github.com/salute-developers/GigaAM) (MIT, [converted for sherpa-onnx](https://huggingface.co/Dmitriy-yiu/sherpa-onnx-nemo-transducer-punct-giga-am-v4-ru-en-2026-11-28)); echo cancellation by [DTLN-aec](https://github.com/breizhn/DTLN-aec) © Nils L. Westhausen (MIT, [ONNX version with license texts](https://huggingface.co/Dmitriy-yiu/dtln-aec-128-onnx)). Models are downloaded on request in the dictation settings.
