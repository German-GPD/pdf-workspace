# PDF Workspace — Architecture

**Document status:** synchronized with the repository snapshot on 2026-11-29.  
**Application version:** 0.2.0  
**Product status:** early functional MVP; not a BETA release.

This document distinguishes implemented behavior from planned architecture. A technology or module listed as planned must not be treated as an existing implementation.

## 1. Product direction

PDF Workspace is a Windows-first, local-first desktop application for reading and annotating PDF documents. The document remains the primary focus; controls should be compact, clear, and configurable.

### Current product direction
- Windows-first desktop experience with Tauri 2 as the current shell and a standalone Rust Core as the domain/persistence layer.
- Square geometry, restrained surfaces, and compact controls.
- Light and dark themes.
- PDF viewing, document-wide text search, page navigation, and zoom through PDF.js.
- Pen and highlighter annotations; desktop persistence is routed through Rust Core.
- Export annotated documents as a separate PDF copy.
- SQLite-backed recent history, managed PDF library, collections, notes, bookmarks, settings, and backup APIs are available in the core; UI coverage is still being developed.

### Planned product direction
- Complete library UI for folders, collections, favorites, metadata, and managed-file lifecycle.
- UI for bookmarks, notes, richer annotation tools, and full workspace restoration.
- The adaptive, configurable **Monic Control Bar**.
- A more complete settings and personalization system.
- Evaluate a C# / WebView2 host after the Rust Core is reviewed. If adopted, it replaces the Tauri shell and consumes the same Rust Core through the C ABI; the two desktop shells must not be nested or maintained as parallel runtime layers.
- A C# / WebView2 host is a future alternative shell; an initial .NET 8 native interop library now exists, but no C# desktop host is implemented.
- Linux compatibility work after the Windows experience is stabilized.

## 2. Repository layout — current

```text
pdf-workspace/
├── core/                         # Standalone Rust core crate
│   ├── Cargo.toml
│   ├── include/
│   │   └── pdf_workspace_core.h   # Native C ABI header
│   └── src/
│       ├── annotations.rs         # Annotations and bookmarks
│       ├── core.rs                # Core facade, backups, legacy import, managed PDF import
│       ├── database.rs            # SQLite schema and migrations
│       ├── documents.rs           # Documents and recent history
│       ├── error.rs               # Typed core errors
│       ├── ffi.rs                 # JSON dispatcher and C ABI handles
│       ├── library.rs             # Library membership and collections
│       ├── lib.rs                 # Public Rust API
│       ├── models.rs              # Serializable domain models
│       ├── notes.rs               # Document notes
│       ├── settings.rs            # Persistent settings
│       └── workspace.rs           # Workspace paths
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
│           │   ├── core.rs
│           │   └── workspace.rs
│           ├── lib.rs           # Tauri builder and command registration
│           └── main.rs          # Desktop entry point
├── host/                        # Initial .NET native integration layer
│   └── PdfWorkspace.Core/        # SafeHandle-based Rust C ABI client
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
| Local persistence | SQLite in Rust Core | Desktop history, library, annotations, and theme use the Rust API; localStorage remains for browser fallback and one-time legacy import |
| Build tooling | Cargo + Vite + Tauri CLI | Configured in the application package |

The dependency manifest currently includes Tauri API plugins for dialog, filesystem, updater, and process operations. The Rust application registers dialog, filesystem, persisted-scope, updater, and process plugins.

## 4. Current application behavior

The following functionality is present in the 0.2.0 codebase and is described as MVP functionality, not as a fully polished or comprehensively tested release:

- Open a PDF through the desktop file dialog; a browser file-input fallback is also present.
- Render PDF pages with PDF.js.
- Navigate between pages and change zoom.
- Search text across the document.
- Draw with a pen or highlighter on a separate canvas overlay.
- Persist annotation data in SQLite through Rust Core on desktop; browser fallback remains localStorage.
- Export an annotated PDF as a separate copy, preserving the original file.
- Maintain recent-document history and library membership in the Rust Core database on desktop.
- Switch between light and dark appearance; persist the desktop theme through Rust Core settings.
- Check for application updates through the Tauri updater integration.

On desktop, recent history and library entries are read from SQLite, and annotation changes and theme settings are written through the Rust Core API. Browser-only mode retains localStorage fallback. Desktop file access still uses Tauri filesystem APIs.

## 5. Rust core foundation

The repository now contains a standalone Rust library crate at `core/`, separate from the current Tauri desktop adapter.

- `core/src/database.rs` owns SQLite initialization, schema versions 1–5, migration-history validation, WAL configuration, integrity checks, and consistent database snapshots.
- `core/src/documents.rs` manages document records, recent history, favorites, relocation, library membership, SHA-256 fingerprints, and duplicate lookup.
- `core/src/library.rs` manages collections and their document membership.
- `core/src/annotations.rs` manages annotation records and bookmarks; `core/src/notes.rs` manages page-linked notes.
- `core/src/settings.rs` persists validated JSON settings.
- `core/src/core.rs` exposes the `Core` facade, safe backup/restore operations, bounded retention, transactional legacy import, managed PDF import, guarded managed-copy deletion with startup crash recovery, document availability checks, and streaming SHA-256 fingerprinting.
- `core/src/ffi.rs` exposes the JSON dispatcher, reusable native handles, and C ABI; `core/include/pdf_workspace_core.h` documents the native contract.
- Tauri creates one shared `Core` instance at startup. `core_execute` routes desktop IPC through that instance rather than reopening SQLite for every call.
- Managed import, relocation, fingerprinting, membership changes, and deletion are serialized by a dedicated file-operation mutex. Operations that need both locks acquire the file-operation lock before the database lock.
- Backup creation is verified before its path is returned; restore validates schema history and foreign keys, migrates forward, and checks integrity again before success.
- Desktop startup imports recent documents, library entries, annotations, and theme once. The source localStorage entries are not deleted.
- The desktop UI reads recent history and library membership from the core and writes history, library membership, annotations, and theme settings to SQLite. Browser fallback continues to use localStorage.

The Rust core owns structured local data and can import PDF files into its managed library. PDF parsing/rendering, text extraction, and annotated-PDF export remain in PDF.js/PDF-lib. `host/PdfWorkspace.Core/` provides an initial .NET 8 P/Invoke client for the reusable C ABI; a full C# / WebView2 desktop shell has not been implemented or verified.

## 6. Current boundaries and known architectural debt

These are deliberate targets for stabilization and refactoring, not claims that the current MVP already solves them.

1. **Frontend modularity:** application behavior is concentrated in `main.ts`; separate modules are needed for PDF rendering, search, annotations, library/history, settings, and updater behavior.
2. **Persistence verification:** desktop persistence now uses the Rust API; the cutover and legacy migration still need an authorized runtime verification pass. Browser fallback intentionally remains localStorage.
3. **Rust domain layer:** documents, library, annotations, bookmarks, settings, and workspace services exist. PDF processing, updater integration, file watching, and broader recovery workflows remain outside the core.
4. **Error handling:** file access, malformed PDFs, export failures, and interrupted operations need systematic handling and recovery.
5. **Document identity:** generated document IDs survive validated path relocation; on-demand SHA-256 fingerprints support duplicate lookup. Automatic background scans for moved or duplicate files remain out of scope.
6. **Testing:** automated and manual coverage must be expanded before any BETA claim.
7. **Security:** keep Tauri capabilities narrow, validate file operations, and treat imported PDFs as untrusted input.

## 7. Target modular architecture

The following is a target for upcoming refactoring. Do not create empty modules solely to make the tree look complete; introduce them when functionality is moved and verified.

```text
pdf-workspace/
├── core/                    # Existing standalone Rust domain crate
│   ├── src/                 # Documents, library, notes, annotations, settings, SQLite
│   └── include/             # Versioned C ABI for native desktop hosts
├── app/
│   ├── src/
│   │   ├── app/             # App startup and shared lifecycle
│   │   ├── components/      # Reusable UI components
│   │   ├── pdf/             # PDF.js loading, rendering, navigation, search
│   │   ├── annotations/     # Drawing tools and PDF export
│   │   ├── library/         # Core-backed library and recent files
│   │   ├── settings/        # Core-backed preferences and appearance
│   │   ├── updater/         # Update checks and user flow
│   │   ├── styles/          # Tokens, themes, component styles
│   │   └── main.ts          # Small application entry point
│   └── src-tauri/
│       └── src/
│           ├── commands/    # Thin IPC adapter only
│           ├── lib.rs
│           └── main.rs
└── docs/
    ├── CORE_API.md
    └── decisions/           # Architecture decisions and migration notes
```

The current Tauri adapter and the future C# host are alternative desktop shells over the same core. The .NET interop library is only a native client, not a desktop shell. If the C# / WebView2 host is selected, it will replace Tauri rather than wrap or sit beside it.

## 8. Data and storage direction

### Current
- Structured records for documents, recent history, library membership, collections, annotations, bookmarks, and settings are stored in SQLite by Rust Core.
- The legacy localStorage snapshot is imported transactionally at desktop startup; the original localStorage values remain untouched.
- The desktop UI now reads recent history and library membership from the Rust Core API and writes new history, library membership, annotation changes, and theme settings to SQLite. The core also exposes first-class notes and bookmark APIs for the next UI feature stage.
- PDF files remain in their source locations when opened; adding a file to the library copies it into the app-owned `library/` directory.
- Desktop file access and PDF rendering still use Tauri filesystem APIs and PDF.js/PDF-lib.

### Planned
- Add optional background duplicate scanning and assisted search for files moved outside the application's control.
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
- Whether to add opt-in background fingerprint scanning and moved-file discovery.
- Annotation undo/redo and crash-recovery model.
- Multi-document experience: tabs, split view, or both.
- Final Monic Control Bar interaction model.
- Portable mode and user-selected data location.
- Linux compatibility strategy.
- Release signing, installer, and update distribution policy.
