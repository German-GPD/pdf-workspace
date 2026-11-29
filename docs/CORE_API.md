# PDF Workspace Core API

**Status:** active implementation; JSON/C ABI major version 1; the external compatibility contract is not yet release-frozen.

The Rust core is the owner of workspace persistence and document-domain records. Desktop shells should resolve the application-data directory and call this crate; they must not implement a second copy of the domain rules.

## Crate layout

- `core/src/core.rs` — public `Core` facade.
- `core/src/database.rs` — SQLite connection, schema migrations, integrity checks, and backups.
- `core/src/documents.rs` — document records, recent history, favorites, library membership, and fingerprint lookup.
- `core/src/library.rs` — collections and document membership.
- `core/src/annotations.rs` — annotations and bookmarks.
- `core/src/notes.rs` — page-linked notes.
- `core/src/settings.rs` — validated JSON settings.
- `core/src/ffi.rs` — JSON action dispatcher, one-shot C ABI, and reusable native handles.
- `core/include/pdf_workspace_core.h` — native C header.

## Workspace layout

The host supplies the application's private data directory. The core creates only these known subdirectories:

| Directory | Purpose |
|---|---|
| `database/` | SQLite database and SQLite-managed journal files |
| `library/` | Application-managed PDF copies |
| `annotations/` | Reserved for annotation exports and attachments |
| `backups/` | Database snapshots created by the core |
| `cache/` | Disposable cache data and crash-recovery staging for managed-file deletion |

The database path is `database/pdf-workspace.sqlite3`. The current schema version is 5.

## SQLite schema

Migrations are transactional and tracked using both `PRAGMA user_version` and `schema_migrations`. A database newer than the core's supported schema is rejected instead of being silently modified.

| Version | Changes |
|---|---|
| 1 | Documents, recent history, collections, collection membership, bookmarks, annotations, and JSON settings |
| 2 | Query indexes for recents, bookmarks, annotations, and collection membership |
| 3 | Explicit library membership on document records and a library listing index |
| 4 | First-class page-linked notes and a document/page index |
| 5 | SHA-256 document fingerprints and an index for duplicate lookup |

SQLite is opened with foreign keys enabled, a five-second busy timeout, WAL journaling, and NORMAL synchronous mode. Deleting a document cascades to its recent record, collection memberships, bookmarks, and annotations.

## JSON action contract

The native entry point accepts a UTF-8 JSON request:

```json
{
  "action": "documents.list",
  "payload": {
    "query": "report",
    "favoritesOnly": false
  }
}
```

Every response is a UTF-8 JSON envelope:

```json
{ "ok": true, "data": [] }
```

or

```json
{ "ok": false, "error": "Readable error description" }
```

Supported actions:

| Action | Required payload | Result |
|---|---|---|
| `core.apiVersion` | none | Major JSON/C ABI contract version |
| `workspace.info` | none | Workspace paths and schema version |
| `database.integrityCheck` | none | SQLite integrity result |
| `backup.create` | none | New backup path |
| `backup.verify` | `path` | Checks SQLite integrity, foreign keys, schema compatibility, and migration history; path must be inside `backups/` |
| `backup.restore` | `path` | Restores a verified backup and returns an automatic pre-restore safety snapshot |
| `backup.prune` | optional `keepLatest` | Removes older core-created SQLite backups; keeps at least one |
| `migration.importLegacy` | `recent`, `library`, `annotations`, optional `theme` | Import report; idempotent |
| `documents.register` | `path`, `fileName`, optional `fileSize`, `pageCount` | Document |
| `documents.get` | `id` | Document or null |
| `documents.checkAvailability` | none | Reports missing and available registered file paths |
| `documents.fingerprint` | `id` | Calculates and persists a streaming SHA-256 fingerprint |
| `documents.findDuplicates` | `id` | Finds other registered documents with identical contents |
| `documents.list` | optional `query`, `favoritesOnly` | All registered documents |
| `documents.open` | `id`, optional `page`, optional `zoom` | Marks a document as opened and updates its recent timestamp |
| `documents.updatePosition` | `id`, `page`, `zoom` | Updates the saved reading position without changing recent ordering |
| `documents.recent` | optional `limit` | Recent documents |
| `documents.setFavorite` | `id`, `favorite` | Updated document |
| `documents.relocate` | `id`, `newPath`, `newFileName` | Validates and stores the canonical path of an existing PDF file |
| `documents.clearRecent` | none | null |
| `documents.remove` | `id` | Removes an external document record only; managed library files are rejected and must use `library.removeManagedPdf` |
| `library.importPdf` | `path`, optional `pageCount` | Validates and fingerprints the PDF, reuses an identical valid managed copy, or atomically copies and registers a new one |
| `library.removeManagedPdf` | `id` | Removes a managed copy and its database records; never deletes an external original |
| `library.listDocuments` | optional `query` | Documents marked as in-library |
| `library.setDocumentMembership` | `id`, `inLibrary` | Updated document |
| `library.createCollection` | `name`, optional `description` | Collection |
| `library.listCollections` | none | Collections and document counts |
| `library.listCollectionDocuments` | `collectionId` | Documents in a collection |
| `library.updateCollection` | `id`, `name`, optional `description` | Updated collection |
| `library.addDocument` | `collectionId`, `documentId` | Adds a document to a collection |
| `library.removeDocument` | `collectionId`, `documentId` | Removes a document from a collection |
| `library.deleteCollection` | `id` | Deletes a collection without deleting its documents |
| `annotations.save` | `documentId`, `page`, `kind`, `payload` | Annotation |
| `annotations.update` | `id`, `page`, `kind`, `payload` | Updated annotation |
| `annotations.list` | `documentId`, optional `page` | Annotations |
| `annotations.replace` | `documentId`, `items` | Atomically replaces a document's annotation set |
| `annotations.delete` | `id` | null |
| `bookmarks.add` | `documentId`, `page`, `label` | Bookmark |
| `bookmarks.list` | `documentId` | Bookmarks |
| `bookmarks.delete` | `id` | null |
| `notes.create` | `documentId`, `page`, `title`, `content` | Note |
| `notes.get` | `id` | Note or null |
| `notes.update` | `id`, `page`, `title`, `content` | Updated note |
| `notes.list` | `documentId` | Notes |
| `notes.delete` | `id` | null |
| `settings.set` | `key`, `value` | Setting |
| `settings.get` | `key` | Setting or null |
| `settings.list` | none | All settings |
| `settings.remove` | `key` | null |

Action names and JSON field names are case-sensitive. Unknown actions and invalid input return an error envelope. Numeric and boolean fields are type-checked rather than silently coerced; page numbers must be positive, and zoom must be finite and in the supported range. Document paths and display names have explicit length limits. Search treats `%` and `_` as literal characters. Managed import, managed deletion, registration, relocation, fingerprinting, and membership changes are serialized by the core's file-operation lock to avoid conflicting file/database transitions.

## C ABI ownership

The shared library exports:

- `pdf_workspace_core_version()` — crate version string
- `pdf_workspace_core_api_version()` — integer major version of the native/JSON contract
- `pdf_workspace_core_initialize_workspace_json(root_utf8)`
- `pdf_workspace_core_execute_json(root_utf8, request_json)` — one-shot convenience call
- `pdf_workspace_core_create(root_utf8, out_handle)` — creates a reusable core instance
- `pdf_workspace_core_execute_handle_json(handle, request_json)` — executes against that instance
- `pdf_workspace_core_destroy(handle)` — closes the instance
- `pdf_workspace_core_string_free(value)`

All returned `char*` values are allocated by the Rust library. The caller must copy the UTF-8 contents and release every returned pointer exactly once with `pdf_workspace_core_string_free`. Never release them with the C runtime or .NET allocator.

Example C# interop pattern:

```csharp
using System;
using System.Runtime.InteropServices;

internal static class PdfWorkspaceNative
{
    [DllImport("pdf_workspace_core", CallingConvention = CallingConvention.Cdecl)]
    internal static extern IntPtr pdf_workspace_core_execute_json(
        IntPtr rootUtf8,
        IntPtr requestUtf8);

    [DllImport("pdf_workspace_core", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void pdf_workspace_core_string_free(IntPtr value);

    internal static string Execute(string appDataPath, string requestJson)
    {
        IntPtr root = Marshal.StringToCoTaskMemUTF8(appDataPath);
        IntPtr request = Marshal.StringToCoTaskMemUTF8(requestJson);
        try
        {
            IntPtr result = pdf_workspace_core_execute_json(root, request);
            if (result == IntPtr.Zero)
                throw new InvalidOperationException("Rust core returned a null response.");

            try
            {
                return Marshal.PtrToStringUTF8(result)
                    ?? throw new InvalidOperationException("Rust core returned invalid UTF-8.");
            }
            finally
            {
                pdf_workspace_core_string_free(result);
            }
        }
        finally
        {
            Marshal.FreeCoTaskMem(root);
            Marshal.FreeCoTaskMem(request);
        }
    }
}
```

The one-shot example above reopens SQLite for each request. A native desktop host should prefer the reusable handle API so the core keeps one database connection for the host's lifetime. Every returned JSON string still belongs to the core and must be released with the matching native free function. Reusable-handle P/Invoke signatures for a long-running C# host:

```csharp
[DllImport("pdf_workspace_core", CallingConvention = CallingConvention.Cdecl)]
static extern IntPtr pdf_workspace_core_create(IntPtr rootUtf8, out IntPtr handle);

[DllImport("pdf_workspace_core", CallingConvention = CallingConvention.Cdecl)]
static extern IntPtr pdf_workspace_core_execute_handle_json(IntPtr handle, IntPtr requestUtf8);

[DllImport("pdf_workspace_core", CallingConvention = CallingConvention.Cdecl)]
static extern void pdf_workspace_core_destroy(IntPtr handle);

// After copying each returned JSON string, release it with:
// pdf_workspace_core_string_free(responsePointer)
//
// Call pdf_workspace_core_destroy exactly once when the host closes.
// Do not destroy a handle while another thread is executing a request.
```

The repository now includes an initial .NET 8 interop library at `host/PdfWorkspace.Core/`. It wraps the reusable handle in `SafeHandle`, encodes inputs as UTF-8, and releases every Rust-owned response string. The library and native calls have not yet been build- or runtime-verified. The native library must be built for the target architecture and placed where the host's native loader can find it.

## Native library build output

When the project owner authorizes a build, the standalone crate can produce its native library with:

```powershell
cargo build --release --manifest-path core/Cargo.toml
```

With the default target directory, the release library is placed under `core/target/release/`:

- Windows: `pdf_workspace_core.dll`
- Linux: `libpdf_workspace_core.so`
- macOS: `libpdf_workspace_core.dylib`

The native library architecture must match the desktop host process (for example, x64 host with x64 library). The current Tauri application still uses the Rust crate as an `rlib`; this native-library output is intended for the future C# host and is not currently loaded by the application.

## Legacy data migration

The earlier MVP stored recent documents, library entries, annotations, and theme in localStorage. On desktop startup, the Tauri frontend sends that legacy snapshot to `migration.importLegacy`. After migration, desktop history, library membership, annotations, and theme use the Rust Core API and SQLite. Browser-only mode retains localStorage as its fallback.

The core validates the snapshot shape, imports it in one SQLite transaction, and writes a migration marker only after success. Empty or malformed snapshots are rejected without consuming the one-time marker. Repeated calls return `alreadyImported: true`. The original localStorage values are not deleted or rewritten by this migration.

The first import preserves document paths, names, recent timestamps, library membership, annotation payloads, and the theme. It does not import notes or bookmarks because the previous MVP did not store those records. It does not yet move PDF file bytes into managed storage.

## Current limitations

- `documents.checkAvailability` reports whether registered paths currently resolve to files. `documents.relocate` only accepts an existing PDF and stores its canonical path. These operations do not automatically search the disk for moved files.
- `documents.fingerprint` streams the file through SHA-256, validates the PDF header, detects basic concurrent file changes, and persists the digest. `documents.findDuplicates` recalculates the selected file's digest and returns records whose stored fingerprint matches. Managed imports are fingerprinted automatically; other registered documents must be fingerprinted individually before they can be found by duplicate lookup. The core does not scan the entire library automatically.
- On startup, the core recovers interrupted managed-file deletions: staged files are restored when the document record still exists, and stale staged files are cleaned when the record was already deleted. Conflicting files are preserved in the recovery area rather than overwritten.
- Managed PDF import validates the file extension and PDF header, calculates a SHA-256 fingerprint, refreshes candidate managed-file hashes before deduplication, copies from an already-open source handle to a temporary file, verifies copied size and fingerprint, atomically renames it into the app-owned library, and registers metadata plus the fingerprint in a SQLite transaction. If registration fails, the copied file is removed. Managed deletion moves the copy into a private trash staging area before the database transaction; on transaction failure the file is restored. External source files are rejected. PDF parsing, page rendering, text extraction, and annotated-PDF export remain in the TypeScript/PDF.js/PDF-lib frontend. The core stores structured annotations, bookmarks, and notes but does not parse PDF page content.
- A reusable C ABI handle is implemented for native hosts; the convenience one-shot JSON call still opens the database for each request.
- An initial .NET 8 P/Invoke client exists at `host/PdfWorkspace.Core/`; it is not a full C# / WebView2 desktop host and has not been build- or runtime-verified.
- Database backup creation, SQLite integrity and foreign-key verification, schema/migration-history validation, guarded restore with a pre-restore safety snapshot, and bounded retention cleanup are implemented in code; they still require authorized verification.
- The schema and action names are not yet frozen as a stable external compatibility contract.
- All code and tests require an authorized build/test pass before being considered verified.
