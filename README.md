<p align="center">
  <img src="assets/readme-cover.svg" alt="PDF Workspace — концепция интерфейса" width="100%">
</p>

<h1 align="center">PDF Workspace</h1>
<p align="center"><strong>Ваши документы. Ваше пространство.</strong></p>

<p align="center"><a href="https://github.com/German-GPD/pdf-workspace/releases/latest/download/PDF-Workspace-setup.exe"><img src="https://img.shields.io/badge/Download-Windows%20Installer-254d35?style=for-the-badge&logo=windows&logoColor=white" alt="Download PDF Workspace for Windows"></a></p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-desktop-254d35?style=flat-square" alt="Windows">
  <img src="https://img.shields.io/badge/Free_to_use-yes-527858?style=flat-square" alt="Free to use">
  <img src="https://img.shields.io/badge/License-PW--FUL-254d35?style=flat-square" alt="PW-FUL">
  <img src="https://img.shields.io/badge/Progress-20%25-527858?style=flat-square" alt="Project progress: 20%">
  <img src="https://img.shields.io/badge/Status-Early%20MVP-527858?style=flat-square" alt="Early MVP">
  <img src="https://img.shields.io/badge/Languages-RU%20%7C%20EN%20%7C%20ES-527858?style=flat-square" alt="Languages">
</p>

### Project progress

<p align="center">
  <strong>20% · Early MVP</strong><br>
  <code>████░░░░░░░░░░░░░░░░</code>
</p>

| Milestone | Meaning |
|---|---|
| **0–69%** | Active development; progress is updated as features are implemented, tested, and accepted. |
| **70% — BETA** | Target beta checkpoint. We reach it only when the project owner confirms that the application works well and approves the beta status. |
| **71–99%** | Beta testing, fixes, compatibility checks, and release preparation. |
| **100% — 1.0** | Stable release target after final acceptance. |

Progress is a manual project indicator, not an automated code-coverage or task-count metric. It will be increased gradually as work is completed and verified. Existing MVP functionality is included in the initial 20% baseline; planned or unverified features do not count as completed.

<p align="center">
  <a href="#русский">Русский</a> · <a href="#english">English</a> · <a href="#español">Español</a> ·
  <a href="https://github.com/German-GPD/pdf-workspace/releases/latest/download/PDF-Workspace-setup.exe">Download Windows installer (.exe)</a> · <a href="web/">Website</a> · <a href="https://github.com/German-GPD/pdf-workspace/issues">Issues</a>
</p>

<p align="center">
  <img src="web/assets/sticker-book.svg" width="76" height="76" alt="Book sticker">
  &nbsp;&nbsp;
  <img src="web/assets/sticker-pen.svg" width="76" height="76" alt="Pen sticker">
  &nbsp;&nbsp;
  <img src="web/assets/sticker-spark.svg" width="76" height="76" alt="Spark sticker">
</p>

> [!IMPORTANT]
> **PDF Workspace 0.2.0 — ранний функциональный MVP.** Уже реализованы просмотр PDF, поиск по документу, масштабирование, ручка, маркер, локальное сохранение разметки и экспорт аннотированной копии. История, локальная библиотека и механизм подписанных обновлений также включены. Первый публичный установщик будет опубликован в GitHub Releases после настройки секрета подписи.

---

## Русский

**PDF Workspace** — бесплатное настольное приложение для Windows, которое объединит чтение, организацию и аннотирование PDF-документов. Проект в первую очередь ориентирован на учителей, учащихся и всех, кто регулярно работает с документами.

### Что планируется

| Раздел | Возможности |
|---|---|
| **PDF Viewer** | Просмотр страниц, поиск по всему тексту документа, навигация и масштабирование |
| **Library** | Библиотека PDF, папки, коллекции, поиск, сортировка и избранное |
| **Recent files** | История открытых документов и продолжение чтения |
| **Annotations** | Ручка и маркер; разметка сохраняется локально для каждого документа |
| **Bookmarks & Notes** | Закладки с названиями и заметки к документам или страницам |
| **Export** | Экспорт аннотированной версии в отдельную PDF-копию без изменения оригинала |
| **Workspace** | Восстановление последней страницы, масштаба и позиции чтения |
| **Appearance** | Светлая и тёмная темы, системный акцент Windows |
| **Updates** | Проверка обновлений и установка новых версий |

### Monic Control Bar

Адаптивная настраиваемая панель управления — фирменный компонент, который планируется переиспользовать в проектах German'$ GPD.

- Перестановка кнопок и настройка порядка действий.
- Скрытие и возврат отдельных инструментов.
- Отображение: иконки, текст или иконки вместе с текстом.
- Группировка команд и контекстные действия.
- Дополнительное меню для редко используемых функций.
- Сброс пользовательской конфигурации.

### Интерфейс

- Windows Native, чёткая геометрия и компактные панели.
- Светлая и тёмная темы с выбором при первом запуске и в настройках.
- Системный цвет акцента Windows.
- Тонкие разделители вместо тяжёлых карточек.
- Режимы: обычный, компактный и фокус.
- Максимум пространства для PDF, минимум визуального шума.

### Работа с документами

- **Открыть файл** — оригинал остаётся в исходной папке, приложение сохраняет запись в истории.
- **Добавить в библиотеку** — PDF копируется в управляемое хранилище.
- Удаление записи из библиотеки не должно удалять исходный файл.
- Аннотации хранятся отдельно от оригинала.
- Экспорт создаёт новую PDF-копию, не перезаписывая исходник.
- Расположение данных можно будет выбрать: Documents, отдельная папка или диск.

### Технологии

| Технология | Статус | Назначение |
|---|---|---|
| Tauri 2 + Rust | Реализовано | Текущая desktop-оболочка и системная интеграция |
| Rust Core | Активная разработка | Отдельный crate, SQLite, миграции, документы, SHA-256 fingerprints и поиск дубликатов, managed PDF-библиотека, коллекции, аннотации, заметки, закладки, настройки, backup/restore и JSON/C ABI |
| WebView2 | Windows runtime | Отображение интерфейса приложения в Windows |
| TypeScript + Vite | Реализовано | Frontend приложения |
| PDF.js | Реализовано | Отображение PDF и работа с текстовым слоем |
| PDF-lib | Реализовано | Экспорт аннотированной PDF-копии |
| Canvas | Реализовано | Слой ручки и маркера |
| localStorage + Tauri FS | Совместимость и browser fallback | Старые данные импортируются; браузерный режим продолжает использовать localStorage |
| SQLite (rusqlite) | Реализовано в Core | База документов, истории, коллекций, аннотаций, закладок, заметок, настроек, резервных копий и миграций |
| .NET 8 / C# interop | Начальный мост добавлен | Безопасный P/Invoke-клиент для существующего Rust C ABI; полноценная C# / WebView2-оболочка пока не реализована |
| Vue | Не выбран | Возможный вариант для будущего обновления frontend |

Текущий интерфейс написан на TypeScript и CSS без Vue. В `host/PdfWorkspace.Core/` добавлен начальный .NET 8 interop-клиент для будущей C# / WebView2-оболочки; он использует существующий Rust C ABI и пока не является самостоятельным desktop-приложением. SQLite подключён к отдельному Rust Core: история, библиотека PDF, аннотации и тема в desktop-режиме уже проходят через API ядра; ядро также поддерживает заметки, закладки, безопасный импорт и удаление managed-копий PDF, проверку доступности файлов, SHA-256 fingerprints и поиск дубликатов, а также резервное копирование. Существующие данные localStorage импортируются при запуске; браузерный режим сохраняет fallback на localStorage. Контракт ядра описан в [CORE_API.md](docs/CORE_API.md).

### Дорожная карта

- [x] Создание репозитория и концепции.
- [x] Подготовка лицензии PW-FUL.
- [x] Первичная структура сайта GitHub Pages.
- [x] Базовая архитектура Tauri 2 + Rust + TypeScript + PDF.js.
- [x] Отдельный Rust Core с SQLite, миграциями и базовыми доменными сервисами.
- [x] Первичный JSON/C ABI и импорт существующих localStorage-данных.
- [x] Окно приложения, открытие PDF, просмотр страниц, навигация и масштабирование.
- [x] Поиск текста по всему документу.
- [x] Ручка и маркер с локальным сохранением аннотаций.
- [x] Экспорт размеченной PDF-копии без перезаписи оригинала.
- [x] Недавние документы, локальная библиотека и светлая/тёмная тема.
- [x] Подготовлен подписанный механизм обновления и Windows NSIS-сборка.
- [ ] Закладки, заметки, папки и расширенное управление библиотекой.
- [ ] Поворот, режим двух страниц и дополнительные инструменты разметки.
- [ ] Настраиваемая Monic Control Bar.
- [ ] Первый публичный релиз и полное тестирование на Windows.

### Сайт и загрузки

- **Rust Core API:** [документация ядра](docs/CORE_API.md).
- **Сайт:** исходники находятся в [web/](web/). Для публикации включите GitHub Pages через **Settings → Pages → GitHub Actions**.
- **Скачать Windows-установщик (.exe):** [PDF-Workspace-setup.exe](https://github.com/German-GPD/pdf-workspace/releases/latest/download/PDF-Workspace-setup.exe) — ссылка активируется после первого подписанного релиза.
- **Все версии:** [GitHub Releases](https://github.com/German-GPD/pdf-workspace/releases).
- **Обратная связь:** [GitHub Issues](https://github.com/German-GPD/pdf-workspace/issues).
- **Сотрудничество:** [Telegram · @german_me](https://t.me/german_me).

### Лицензия

Проект распространяется по **[PDF Workspace Free Use License (PW-FUL)](LICENSE)**.

- Бесплатное использование.
- Изучение и изменение исходного кода разрешены.
- Распространение оригинальных и изменённых версий разрешено бесплатно при сохранении лицензии, авторства и ссылки на оригинал.
- Продажа копий и модифицированных версий запрещена.
- Добровольные донаты автору разрешены.
- Сотрудничество и отдельные разрешения: [@german_me](https://t.me/german_me).

---

## English

**PDF Workspace** is an early functional Windows desktop application for reading and annotating PDF documents, with additional library and personalization features planned. It is primarily designed for teachers, students, and anyone who works with documents regularly.

### Planned features

- PDF viewer: text search, zoom, rotation, and two-page mode.
- Local library: folders, collections, favorites, search, and recent files.
- Annotations: pen, highlighter, eraser, shapes, arrows, and text notes.
- Bookmarks and notes linked to documents or pages.
- Separate PDF export that preserves the original file.
- Workspace restoration: last page, zoom, and reading position.
- Light and dark themes with the Windows system accent.
- Normal, Compact, and Focus workspace modes.

### Monic Control Bar

A reusable adaptive toolbar concept: reorder and hide actions, choose icons or labels, group commands, use contextual actions, and restore defaults.

### Planned technology

Current: Rust Core (rusqlite/SQLite) · Tauri 2 · WebView2 · TypeScript · PDF.js · PDF-lib · Vite. Initial C#/.NET 8 native interop library added; full C# desktop host and Vue remain planned / under evaluation.

The stack is preliminary. Dependency compatibility, licensing, and the PDF annotation export approach will be reviewed before release.

### Project status

**20% complete · Early functional MVP · version 0.2.0.** The 70% mark is reserved for the BETA checkpoint and will be reached only after the project owner confirms that the application works well and approves beta status. PDF viewing, document-wide text search, pen/highlighter annotations, local annotation persistence and annotated PDF export are implemented. The first signed installer will be published through GitHub Releases after the updater signing secret is configured.

- [Rust Core API](docs/CORE_API.md)
- [Website source](web/)
- [Download Windows installer (.exe)](https://github.com/German-GPD/pdf-workspace/releases/latest/download/PDF-Workspace-setup.exe) — available after the first signed release.
- [GitHub Releases](https://github.com/German-GPD/pdf-workspace/releases)
- [Issues](https://github.com/German-GPD/pdf-workspace/issues)
- [PW-FUL License](LICENSE)
- [Contact and cooperation](https://t.me/german_me)

---

## Español

**PDF Workspace** es una aplicación de escritorio funcional en fase MVP para Windows, destinada a leer y anotar documentos PDF; las funciones avanzadas de biblioteca y personalización siguen en desarrollo. Está pensada principalmente para docentes, estudiantes y cualquier persona que trabaje habitualmente con documentos.

### Funciones previstas

- Visor PDF: búsqueda de texto, zoom, rotación y vista de dos páginas.
- Biblioteca local: carpetas, colecciones, favoritos, búsqueda y archivos recientes.
- Anotaciones: lápiz, resaltador, borrador, figuras, flechas y notas de texto.
- Marcadores y notas vinculados a documentos o páginas.
- Exportación a una copia PDF independiente, conservando el original.
- Recuperación del estado de lectura: página, zoom y posición.
- Temas claro y oscuro con el color de acento de Windows.
- Modos Normal, Compacto y Enfoque.

### Monic Control Bar

Concepto de barra adaptable y reutilizable: reordenar u ocultar acciones, elegir iconos o etiquetas, agrupar comandos y restaurar la configuración inicial.

### Tecnologías previstas

Actual: Rust Core (rusqlite/SQLite) · Tauri 2 · WebView2 · TypeScript · PDF.js · PDF-lib · Vite. Se ha añadido una biblioteca inicial de interoperabilidad nativa C#/.NET 8; el host de escritorio C# completo y Vue siguen previstos / en evaluación.

La arquitectura es preliminar. La compatibilidad, las licencias de dependencias y la exportación de anotaciones se revisarán antes del lanzamiento.

### Estado del proyecto

**20% completado · MVP funcional inicial · versión 0.2.0.** El 70% está reservado para el punto de control BETA y solo se alcanzará cuando el propietario del proyecto confirme que la aplicación funciona bien y apruebe el estado beta. Ya funcionan el visor PDF, la búsqueda de texto en el documento, las anotaciones con lápiz y resaltador, el guardado local de anotaciones y la exportación de una copia PDF. El primer instalador firmado se publicará en GitHub Releases después de configurar la clave de firma.

- [API del núcleo Rust](docs/CORE_API.md)
- [Código del sitio](web/)
- [Descargar instalador Windows (.exe)](https://github.com/German-GPD/pdf-workspace/releases/latest/download/PDF-Workspace-setup.exe) — disponible tras la primera versión firmada.
- [Versiones](https://github.com/German-GPD/pdf-workspace/releases)
- [GitHub Issues](https://github.com/German-GPD/pdf-workspace/issues)
- [Licencia PW-FUL](LICENSE)
- [Contacto y colaboraciones](https://t.me/german_me)

---

<p align="center">
  <sub>Designed with focus by <a href="https://github.com/German-GPD">German-GPD</a> · PDF Workspace</sub>
</p>
