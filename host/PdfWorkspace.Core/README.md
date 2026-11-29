# PdfWorkspace.Core

A small .NET 8 interop library for the existing PDF Workspace Rust Core.

This is a native integration layer, not a desktop shell. It does not create a second
database or duplicate document rules. The Rust Core remains the single owner of
workspace persistence and document-domain operations.

## Native dependency

Build the Rust crate as a shared library for the same architecture as the .NET
process. On Windows, the expected native library name is:

`pdf_workspace_core.dll`

The library must be deployed beside the host executable or in a directory that
the Windows native loader can resolve. The C ABI is declared in
`core/include/pdf_workspace_core.h`.

## Minimal usage

```csharp
using PdfWorkspace.Core;

using var core = PdfWorkspaceCore.Open(
    Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "German-GPD",
        "PDF Workspace"));

var recent = core.Execute("documents.recent", new { limit = 20 });
Console.WriteLine(recent);
```

Use the action names and payload fields documented in [CORE_API.md](../../docs/CORE_API.md).
The returned `JsonElement` is detached from the native response buffer and can
outlive the call.

## Ownership and safety

- Every Rust-owned response string is released through
  `pdf_workspace_core_string_free`, including error responses.
- Input strings are encoded as UTF-8 and their managed buffers are freed after
  each call.
- The reusable native handle is wrapped in `SafeHandle` and destroyed once.
- The Rust Core owns SQLite, migrations, backups, and managed PDF operations.
- Do not unload the native library while a `PdfWorkspaceCore` instance is alive.
- The native DLL and .NET process must have matching architectures.

## Current boundaries

The existing Tauri 2 application remains the active desktop shell. This library
is the first C# integration layer for a future C# / WebView2 host; it does not
replace Tauri or claim that a C# desktop application is complete.

Build and runtime verification are pending explicit project-owner authorization.
