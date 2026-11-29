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
| Backend language | Rust | Current Rust entry point registers Tauri plugins; custom domain commands are not yet organized into modules |
| Windows web runtime | WebView2 | Used by the Windows Tauri desktop application |
| Frontend | TypeScript + Vite | Current UI uses browser DOM APIs and CSS; no Vue framework is configured |
| PDF rendering | PDF.js (`pdfjs-dist`) | Loads and renders PDF pages |
| PDF export | PDF-lib (`pdf-lib`) | Used for producing annotated PDF copies |
| Annotation display | Canvas | Overlay for pen and highlighter strokes |
| Local persistence | Browser localStorage and Tauri filesystem APIs | Recent items, library entries, and annotation data; persistence is not yet unified in a database |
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

The current data model is lightweight. Recent documents, library entries, and annotations use localStorage; opening and reading desktop files use Tauri filesystem APIs. There is no SQLite dependency in the current package manifests.

## 5. Initial Rust core foundation

The repository now contains a standalone Rust library crate at `core/`, separate from the current Tauri desktop adapter.

- `core/src/workspace.rs` contains framework-independent workspace metadata and directory initialization.
- `core/src/lib.rs` exposes the Rust API and a small C ABI for core version retrieval, workspace initialization via JSON, and freeing returned strings.
- `core/include/pdf_workspace_core.h` documents the C ABI for native callers.
- The current Tauri application consumes the core through a local Cargo path dependency and a thin adapter in `app/src-tauri/src/commands/workspace.rs`.
- The desktop frontend invokes workspace initialization at startup. The core creates only its known app-owned directories: `library`, `annotations`, `backups`, and `cache`.
- The C ABI is intended as a future integration boundary for a C# / WebView2 host. No C# host has been added or connected yet.

This is a foundation, not a complete core. Database storage, document indexing, PDF operations, settings, and update services remain future work.

## 6. Current boundaries and known architectural debt

These are deliberate targets for stabilization and refactoring, not claims that the current MVP already solves them.

1. **Frontend modularity:** application behavior is concentrated in `main.ts`; separate modules are needed for PDF rendering, search, annotations, library/history, settings, and updater behavior.
2. **Persistence:** localStorage is simple but is not a robust long-term data layer for a growing library. A database choice and migration strategy remain open.
3. **Rust domain layer:** workspace metadata and initialization now live in a standalone crate; document, PDF, settings, and update services still need to be designed and separated.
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
- Recent documents, library entries, and annotation records are stored in localStorage.
- PDF files remain in their source locations when opened.
- Desktop file access is performed through Tauri filesystem APIs.
- The current implementation does not include SQLite.

### Planned
- Evaluate SQLite for structured metadata such as document records, recent history, bookmarks, notes, settings, and collections.
- Keep PDF bytes separate from metadata.
- Define a versioned schema and safe migrations before adopting a database.
- Define backups and recovery for user-created data.
- Allow a user-selected data location only after path handling and migration behavior are specified.

No database migration should be introduced until the current data model and migration requirements have been documented.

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
- SQLite adoption, schema, and migration strategy.
- Robust document identity for moved or renamed files.
- Annotation undo/redo and crash-recovery model.
- Multi-document experience: tabs, split view, or both.
- Final Monic Control Bar interaction model.
- Portable mode and user-selected data location.
- Linux compatibility strategy.
- Release signing, installer, and update distribution policy.
