# PDF Workspace — Architecture

**Document status:** synchronized with the repository snapshot on 2026-11-29.  
**Application version:** 0.2.0  
**Product status:** early functional MVP; not a BETA release.

This document distinguishes implemented behavior from planned architecture. A technology or module listed as planned must not be treated as an existing implementation.

## 1. Product direction

PDF Workspace is a Windows-first, local-first desktop application for reading and annotating PDF documents. The document remains the primary focus; controls should be compact, clear, and configurable.

### Current product direction
- Windows-first desktop experience built with Tauri 2.
- Square geometry, restrained surfaces, and compact controls.
- Light and dark themes.
- PDF viewing, document-wide text search, page navigation, and zoom.
- Pen and highlighter annotations stored locally.
- Export annotated documents as a separate PDF copy.
- Local recent-document history and a basic library.

### Planned product direction
- A full document library with folders, collections, favorites, and metadata.
- Bookmarks, notes, richer annotation tools, and workspace restoration.
- The adaptive, configurable **Monic Control Bar**.
- A more complete settings and personalization system.
- Linux compatibility work after the Windows experience is stabilized.

## 2. Repository layout — current

```text
pdf-workspace/
├── core/                         # Standalone Rust core crate
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs                 # Rust API and C ABI boundary
│       └── workspace.rs           # Workspace metadata and initialization
├── app/
│   ├── index.html
│   ├── package.json
│   ├── src/
│   │   ├── main.ts              # Current frontend entry point and application logic
│   │   ├── style.css            # Current application styles
│   │   └── vite-env.d.ts
│   └── src-tauri/
│       ├── Cargo.toml
│       ├── tauri.conf.json
│       ├── tauri.release.conf.json
│       ├── capabilities/
│       ├── icons/
│       └── src/
│           ├── commands/        # Tauri adapter / IPC commands
│           │   └── workspace.rs
│           ├── lib.rs           # Tauri builder and command registration
│           └── main.rs          # Desktop entry point
├── assets/                      # Repository / README assets
├── docs/
│   ├── ARCHITECTURE.md
│   ├── ROADMAP.md
│   └── decisions/
├── web/                         # Current static project website
├── website/                     # Separate scaffold; not the active website yet
├── .github/workflows/
├── LICENSE
└── README.md
```

The current frontend is intentionally small and mostly centralized in `app/src/main.ts` and `app/src/style.css`. This is the existing MVP structure, not the desired final modular architecture. Refactoring into focused modules is planned as a separate development stage.

## 3. Implemented technology

| Layer | Current implementation | Notes |
|---|---|---|
| Desktop shell | Tauri 2 | Native desktop window and plugin integration |
| Backend language | Rust | Standalone `core/` crate with domain services, SQLite persistence, migrations, and JSON/C ABI; Tauri adapter delegates to it |
| Windows web runtime | WebView2 | Used by the Windows Tauri desktop application |
| Frontend | TypeScript + Vite | Current UI uses browser DOM APIs and CSS; no Vue framework is configured |
| PDF rendering | PDF.js (`pdfjs-dist`) | Loads and renders PDF pages |
| PDF export | PDF-lib (`pdf-lib`) | Used for producing annotated PDF copies |
| Annotation display | Canvas | Overlay for pen and highlighter strokes |
| Local persistence | SQLite in Rust Core + existing localStorage UI state | Core owns structured records; frontend currently imports legacy data but has not fully switched reads/writes to core commands |
| Build tooling | Cargo + Vite + Tauri CLI | Configured in the application package |

The dependency manifest currently includes Tauri API plugins for dialog, filesystem, updater, and process operations. The Rust application registers dialog, filesystem, persisted-scope, updater, and process plugins.

## 4. Current application behavior

The following functionality is present in the 0.2.0 codebase and is described as MVP functionality, not as a fully polished or comprehensively tested release:

- Open a PDF through the desktop file dialog; a browser file-input fallback is also present.
- Render PDF pages with PDF.js.
- Navigate between pages and change zoom.
- Search text across the document.
- Draw with a pen or highlighter on a separate canvas overlay.
- Persist annotation data locally.
- Export an annotated PDF as a separate copy, preserving the original file.
- Maintain recent-document and basic library lists locally.
- Switch between light and dark appearance.
- Check for application updates through the Tauri updater integration.

The current data model is lightweight. Recent documents, library entries, and annotations use localStorage; opening and reading desktop files use Tauri filesystem APIs. SQLite is a dependency of the standalone Rust core crate; the frontend still has legacy localStorage access until the UI integration stage.

## 5. Rust core foundation

The repository now contains a standalone Rust library crate at `core/`, separate from the current Tauri desktop adapter.

- `core/src/database.rs` owns SQLite initialization, schema versions 1–4, WAL configuration, integrity checks, and consistent database snapshots.
- `core/src/documents.rs` manages document records, recent history, favorites, relocation, and library membership.
- `core/src/library.rs` manages collections and their document membership.
- `core/src/annotations.rs` manages annotation records and bookmarks.
- `core/src/settings.rs` persists JSON settings.
- `core/src/core.rs` exposes the `Core` facade and imports legacy localStorage data in a single transaction.
- `core/src/ffi.rs` exposes a JSON action dispatcher and C ABI; `core/include/pdf_workspace_core.h` documents the native contract.
- Tauri consumes the crate through a local Cargo dependency. `core_execute` is the generic desktop IPC bridge.
- Desktop startup initializes SQLite and imports recent documents, library entries, annotations, and theme once. The source localStorage entries are not deleted.

The Rust core now owns structured local data. PDF parsing/rendering, text extraction, and annotated-PDF export remain in PDF.js/PDF-lib. The UI still uses localStorage for its live reads and writes until a separate cutover is implemented. The C# host is not yet connected.

## 6. Current boundaries and known architectural debt

These are deliberate targets for stabilization and refactoring, not claims that the current MVP already solves them.

1. **Frontend modularity:** application behavior is concentrated in `main.ts`; separate modules are needed for PDF rendering, search, annotations, library/history, settings, and updater behavior.
2. **Persistence cutover:** SQLite and the legacy import now exist, but the UI still reads and writes localStorage. The frontend must switch to the Rust API before SQLite becomes the sole source of truth.
3. **Rust domain layer:** documents, library, annotations, bookmarks, settings, and workspace services exist. PDF processing, updater integration, file watching, and broader recovery workflows remain outside the core.
4. **Error handling:** file access, malformed PDFs, export failures, and interrupted operations need systematic handling and recovery.
5. **Document identity:** path-based local keys need a more resilient strategy for renamed, moved, or duplicated files.
6. **Testing:** automated and manual coverage must be expanded before any BETA claim.
7. **Security:** keep Tauri capabilities narrow, validate file operations, and treat imported PDFs as untrusted input.

## 7. Target modular architecture

The following is a target for upcoming refactoring. Do not create empty modules solely to make the tree look complete; introduce them when functionality is moved and verified.

```text
app/
├── src/
│   ├── app/                 # App startup and shared lifecycle
│   ├── components/          # Reusable UI components
│   ├── pdf/                 # Loading, rendering, navigation, search
│   ├── annotations/         # Drawing model, tools, persistence, export
│   ├── library/             # Library, recent files, collections
│   ├── settings/            # Preferences and appearance
│   ├── updater/             # Update checks and user flow
│   ├── styles/              # Tokens, themes, component styles
│   └── main.ts              # Small application entry point
└── src-tauri/
    └── src/
        ├── commands/        # Narrow Tauri command boundary
        ├── storage/         # Persistent data and migrations
        ├── files/           # Validated filesystem operations
        ├── updates/         # Update-related backend logic
        ├── lib.rs
        └── main.rs
```

## 8. Data and storage direction

### Current
- Structured records for documents, recent history, library membership, collections, annotations, bookmarks, and settings are stored in SQLite by Rust Core.
- The legacy localStorage snapshot is imported transactionally at desktop startup; the original localStorage values remain untouched.
- The desktop UI now reads recent history and library membership from the Rust Core API and writes new history, library membership, annotation changes, and theme settings to SQLite. The core also exposes first-class notes and bookmark APIs for the next UI feature stage.
- PDF files remain in their source locations when opened; adding a file to the library copies it into the app-owned `library/` directory.
- Desktop file access and PDF rendering still use Tauri filesystem APIs and PDF.js/PDF-lib.

### Planned
- Add document fingerprinting and robust duplicate/move detection beyond explicit path relocation.
- Verify backup restore, retention, and recovery workflows on supported Windows environments.
- Add user-selected data locations only after path handling and migration behavior are specified.
- Keep PDF bytes separate from structured metadata unless a managed-storage feature is explicitly approved.

## 9. Monic Control Bar

**Status: planned; not implemented as the full configurable toolbar.**

The intended reusable toolbar should support:
- Reordering actions.
- Showing and hiding individual actions.
- Icon-only, label-only, and combined presentation.
- Grouping related commands.
- Context-sensitive actions and an overflow menu.
- Keyboard navigation and accessible tooltips.
- Restoring default configuration.

The toolbar must adapt to available width without obscuring document content. Custom title-bar work must preserve standard Windows drag, resize, snap, minimize, maximize/restore, and close behavior.

## 10. Website boundary

- `web/` is the current static website project referenced by the README.
- `website/` is a separate scaffold and is not the active website implementation.
- The website must remain separate from the desktop application's runtime.
- Download links must point only to real published releases.
- RU / EN / ES content should stay synchronized.

The future application UI redesign is a separate project stage. The current frontend remains TypeScript + CSS + Vite; adopting Vue or another framework requires an explicit architecture decision before implementation.

## 11. Security and reliability principles

- Use narrowly scoped Tauri capabilities and plugin permissions.
- Keep privileged filesystem operations behind the Tauri boundary.
- Validate paths and user-controlled file operations.
- Treat imported PDFs as untrusted input.
- Preserve the original PDF during annotation and export.
- Verify update integrity/signatures before installation.
- Make persistence and recovery behavior explicit.
- Do not claim compatibility or reliability that has not been tested.

## 12. Open decisions

- Whether and when to adopt Vue for the frontend.
- Frontend module boundaries and state-management approach.
- Ongoing SQLite schema evolution and migration compatibility.
- Robust document identity for moved or renamed files.
- Annotation undo/redo and crash-recovery model.
- Multi-document experience: tabs, split view, or both.
- Final Monic Control Bar interaction model.
- Portable mode and user-selected data location.
- Linux compatibility strategy.
- Release signing, installer, and update distribution policy.
