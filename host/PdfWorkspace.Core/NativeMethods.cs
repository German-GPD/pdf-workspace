using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace PdfWorkspace.Core;

internal static class NativeMethods
{
    private const string LibraryName = "pdf_workspace_core";

    [DllImport(LibraryName, EntryPoint = "pdf_workspace_core_api_version", CallingConvention = CallingConvention.Cdecl)]
    internal static extern uint GetApiVersion();

    [DllImport(LibraryName, EntryPoint = "pdf_workspace_core_create", CallingConvention = CallingConvention.Cdecl)]
    internal static extern IntPtr Create(IntPtr rootUtf8, out IntPtr handle);

    [DllImport(LibraryName, EntryPoint = "pdf_workspace_core_execute_handle_json", CallingConvention = CallingConvention.Cdecl)]
    internal static extern IntPtr Execute(SafeCoreHandle handle, IntPtr requestJsonUtf8);

    [DllImport(LibraryName, EntryPoint = "pdf_workspace_core_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void Destroy(IntPtr handle);

    [DllImport(LibraryName, EntryPoint = "pdf_workspace_core_string_free", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void FreeString(IntPtr value);
}

internal sealed class SafeCoreHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    private SafeCoreHandle() : base(ownsHandle: true) { }

    internal SafeCoreHandle(IntPtr handle) : this()
    {
        SetHandle(handle);
    }

    protected override bool ReleaseHandle()
    {
        NativeMethods.Destroy(handle);
        return true;
    }
}
