# PDF Workspace — Development Roadmap

**Last synchronized:** 2026-11-29  
**Current application version:** 0.2.0  
**Current project indicator:** 20% · Early MVP

This roadmap describes the remaining work from the existing functional MVP. Checked items mean that the corresponding capability or project artifact exists in the repository; they do not imply that every edge case has been tested or that the feature is release-ready.

## Development and review rules

1. Work proceeds in numbered stages.
2. At the end of each stage, development pauses for the project owner's review.
3. The next stage starts only after explicit approval.
4. Do not run builds or tests unless the project owner explicitly asks for them. Code and documentation changes can still be reviewed statically.
5. Do not mark a feature complete merely because files or UI controls exist; implementation must be inspected and the feature must be verified.
6. Update the README progress indicator gradually after completed and reviewed work. The percentage is a manual project indicator, not a code-coverage metric.

## Stage 0 — Repository audit

**Status: accepted**

- [x] Inspect the existing repository and current application structure.
- [x] Identify the implemented MVP features and current technology stack.
- [x] Identify documentation drift and known architectural gaps.
- [x] Establish staged development with owner review between stages.

## Stage 1 — Documentation and project baseline

**Status: ready for owner review**

- [x] Synchronize the architecture document with the actual repository.
- [x] Distinguish current implementation from planned technology and features.
- [x] Record current frontend, Rust, PDF, and persistence boundaries.
- [x] Synchronize this roadmap with the actual MVP and agreed stage order.
- [x] Review README wording so current and planned technologies are clearly distinguished.
- [ ] Owner review and acceptance.

## Stage 2 — Stabilize and modularize the existing MVP

**Status: in progress — Rust domain, SQLite, native API, .NET interop bridge, and desktop persistence implemented; verification and owner review remain**

- [x] Create a standalone Rust core crate, independent from the Tauri desktop adapter.
- [x] Add a thin Tauri command adapter and register workspace commands.
- [x] Expose an initial C ABI for future native-host integration and document string ownership.
- [x] Define app-owned local storage areas for library, annotations, backups, and cache.
- [x] Initialize the Rust workspace storage from the desktop startup flow.
- [x] Add domain modules and a shared JSON dispatcher to the standalone Rust core.
- [ ] Map the current `main.ts` responsibilities and identify safe module boundaries.
- [ ] Separate PDF loading/rendering/navigation/search.
- [ ] Separate annotation state, drawing, persistence, and export.
- [ ] Separate recent documents and library behavior.
- [ ] Separate appearance/settings and updater flows.
- [x] Define a C ABI and header for native C# / WebView2 host integration.
- [x] Add an initial .NET 8 interop library with reusable-handle ownership and UTF-8 JSON calls (static review only; build/runtime verification pending).
- [x] Add a generic Tauri IPC bridge that delegates domain requests to the Rust core.
- [ ] Build and verify the planned C# / WebView2 host when authorized.
- [ ] Keep behavior unchanged while extracting modules.
- [ ] Document manual verification scenarios; do not run them without authorization.
- [ ] Owner review and acceptance.

## Stage 3 — Persistence and document model

- [x] Add stable generated document IDs and an explicit path-relocation operation.
- [x] Validate document relocation against an existing PDF and store its canonical path.
- [x] Add streaming SHA-256 content fingerprints and duplicate-file lookup (regression test authored; not yet run).
- [x] Adopt SQLite through rusqlite for structured local metadata.
- [x] Define schema and transactional migrations (versions 1–5), including first-class notes and content fingerprints.
- [x] Add database integrity checks, consistent snapshots, guarded restore, and bounded backup retention.
- [x] Implement the first atomic, idempotent import from existing localStorage data.
- [x] Author regression tests for persistence, migration-history validation, backup/restore, managed PDF import, relocation, fingerprint duplicate detection, literal wildcard search, and JSON dispatch (not yet run).
- [x] Add validated PDF import into managed storage, SHA-256 deduplication, and safe managed-copy deletion without touching original files.
- [x] Recover interrupted managed-file deletion after an application crash without overwriting conflicting files.
- [x] Verify newly created backups and validate schema history and foreign-key integrity before restore.
- [x] Recheck database integrity after restore and schema migration.
- [x] Serialize managed-file operations and document the lock order to avoid concurrent import/delete/relocation races.
- [x] Recover interrupted managed-file deletions on startup without overwriting conflicting files.
- [x] Switch desktop history, library, annotations, and theme persistence to the Rust API; retain localStorage for browser fallback and one-time import.
- [ ] Owner review and acceptance.

## Stage 4 — PDF workspace improvements

- [ ] Improve document loading and error recovery.
- [ ] Add rotation and two-page viewing.
- [ ] Improve search navigation and result feedback.
- [ ] Add bookmarks and notes.
- [ ] Add annotation tools and undo/redo.
- [ ] Improve export reliability while preserving source files.
- [ ] Owner review and acceptance.

## Stage 5 — Monic Control Bar

- [ ] Finalize the toolbar interaction model.
- [ ] Implement action visibility and ordering.
- [ ] Implement groups, overflow, and adaptive behavior.
- [ ] Add icon/label display modes.
- [ ] Add keyboard access and tooltips.
- [ ] Preserve native window controls and document workspace space.
- [ ] Owner review and acceptance.

## Stage 6 — Library and personalization

- [ ] Add folders, collections, and favorites.
- [ ] Add sorting and filtering.
- [ ] Add settings persistence and reset behavior.
- [ ] Improve light/dark themes and system accent handling.
- [ ] Add compact and focus modes.
- [ ] Define data-location selection and migration behavior.
- [ ] Owner review and acceptance.

## Stage 7 — Windows stabilization and BETA checkpoint

- [ ] Define supported Windows versions and WebView2 requirements.
- [ ] Review Tauri capabilities and filesystem permissions.
- [ ] Prepare installer and update-signing configuration.
- [ ] Document manual test scenarios for core workflows.
- [ ] Verify installer, update, and recovery paths when authorized.
- [ ] Fix issues found during owner testing.
- [ ] **Reach 70% only when the project owner confirms that the application works well and explicitly approves BETA.**

## Stage 8 — Website and public release

- [ ] Review and finish the active website in `web/`.
- [ ] Keep Russian, English, and Spanish content synchronized.
- [ ] Add genuine screenshots and feature documentation.
- [ ] Publish download links only for existing release assets.
- [ ] Prepare changelog, license, and release notes.
- [ ] Publish the first approved public release.

## Stage 9 — Linux compatibility

- [ ] Choose and document the Linux support strategy.
- [ ] Review Tauri packaging and WebKitGTK requirements.
- [ ] Check filesystem, dialogs, updates, and file associations.
- [ ] Verify supported distributions and installation instructions.
- [ ] Owner review and acceptance.

## Stage 10 — Stable 1.0

- [ ] Complete release-critical functionality.
- [ ] Resolve known critical and high-priority defects.
- [ ] Review privacy, security, licensing, and update behavior.
- [ ] Publish final documentation and release notes.
- [ ] **Reach 100% only after the project owner accepts the stable 1.0 release.**

## Progress policy

| Range | Meaning |
|---|---|
| 0–69% | Active development |
| **70%** | Owner-approved BETA milestone |
| 71–99% | BETA testing, fixes, compatibility, and release preparation |
| **100%** | Owner-approved stable 1.0 |

The README baseline remains **20%**. The Rust core foundation is active work and is not yet a completed or owner-accepted stage. Progress must not be increased just because initial scaffolding or planned work has been written down.
