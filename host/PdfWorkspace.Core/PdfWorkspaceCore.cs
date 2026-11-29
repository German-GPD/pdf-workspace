using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace PdfWorkspace.Core;

/// <summary>
/// Owns one reusable Rust Core instance. The native library must be available
/// to the process under the name pdf_workspace_core.
/// </summary>
public sealed class PdfWorkspaceCore : IDisposable
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        PropertyNameCaseInsensitive = true
    };

    private readonly SafeCoreHandle _handle;
    private bool _disposed;

    private PdfWorkspaceCore(SafeCoreHandle handle) => _handle = handle;

    /// <summary>The major ABI version supported by this managed bridge.</summary>
    public const uint SupportedApiVersion = 1;

    /// <summary>The major version reported by the loaded native library.</summary>
    public static uint ApiVersion => NativeMethods.GetApiVersion();

    /// <summary>
    /// Opens the Rust Core database beneath the supplied application-data directory.
    /// The Rust Core creates and manages its own known subdirectories.
    /// </summary>
    public static PdfWorkspaceCore Open(string workspaceRoot)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(workspaceRoot);
        if (workspaceRoot.Contains('\0'))
            throw new ArgumentException("Workspace root cannot contain a NUL character.", nameof(workspaceRoot));

        uint nativeApiVersion = ApiVersion;
        if (nativeApiVersion != SupportedApiVersion)
        {
            throw new PdfWorkspaceCoreException(
                $"Incompatible Rust Core ABI version {nativeApiVersion}; this bridge supports version {SupportedApiVersion}.");
        }

        IntPtr root = Marshal.StringToCoTaskMemUTF8(workspaceRoot);
        IntPtr response = IntPtr.Zero;
        IntPtr nativeHandle = IntPtr.Zero;

        try
        {
            response = NativeMethods.Create(root, out nativeHandle);
            EnsureSuccess(response, "create");

            if (nativeHandle == IntPtr.Zero)
                throw new PdfWorkspaceCoreException("Rust Core returned success without a native handle.");

            return new PdfWorkspaceCore(new SafeCoreHandle(nativeHandle));
        }
        catch
        {
            if (nativeHandle != IntPtr.Zero)
                NativeMethods.Destroy(nativeHandle);
            throw;
        }
        finally
        {
            if (response != IntPtr.Zero)
                NativeMethods.FreeString(response);
            Marshal.FreeCoTaskMem(root);
        }
    }

    /// <summary>
    /// Executes a documented Rust Core action and returns a detached JSON value.
    /// The payload is serialized as UTF-8 and the native response is always freed.
    /// </summary>
    public JsonElement Execute(string action, object? payload = null)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        ArgumentException.ThrowIfNullOrWhiteSpace(action);

        string request = JsonSerializer.Serialize(new CoreRequest(action, payload ?? new { }), JsonOptions);
        IntPtr requestUtf8 = Marshal.StringToCoTaskMemUTF8(request);
        IntPtr response = IntPtr.Zero;

        try
        {
            response = NativeMethods.Execute(_handle, requestUtf8);
            using JsonDocument envelope = ParseResponse(response);
            JsonElement root = envelope.RootElement;

            if (!root.TryGetProperty("ok", out JsonElement ok) || !ok.GetBoolean())
            {
                string message = root.TryGetProperty("error", out JsonElement error)
                    ? error.GetString() ?? "Unknown Rust Core error."
                    : "Rust Core returned an invalid response envelope.";
                throw new PdfWorkspaceCoreException(message);
            }

            if (!root.TryGetProperty("data", out JsonElement data))
                throw new PdfWorkspaceCoreException("Rust Core response is missing the data field.");

            return data.Clone();
        }
        finally
        {
            if (response != IntPtr.Zero)
                NativeMethods.FreeString(response);
            Marshal.FreeCoTaskMem(requestUtf8);
        }
    }

    /// <summary>Executes a Rust Core action and deserializes its data payload.</summary>
    public T? Execute<T>(string action, object? payload = null)
    {
        JsonElement data = Execute(action, payload);
        return data.Deserialize<T>(JsonOptions);
    }

    /// <summary>Closes the native Rust Core handle.</summary>
    public void Dispose()
    {
        if (_disposed)
            return;

        _disposed = true;
        _handle.Dispose();
    }

    private static void EnsureSuccess(IntPtr response, string operation)
    {
        using JsonDocument envelope = ParseResponse(response);
        JsonElement root = envelope.RootElement;

        if (!root.TryGetProperty("ok", out JsonElement ok) || !ok.GetBoolean())
        {
            string message = root.TryGetProperty("error", out JsonElement error)
                ? error.GetString() ?? "Unknown Rust Core error."
                : $"Rust Core {operation} returned an invalid response envelope.";
            throw new PdfWorkspaceCoreException(message);
        }
    }

    private static JsonDocument ParseResponse(IntPtr response)
    {
        if (response == IntPtr.Zero)
            throw new PdfWorkspaceCoreException("Rust Core returned a null response pointer.");

        string json = Marshal.PtrToStringUTF8(response)
            ?? throw new PdfWorkspaceCoreException("Rust Core returned an invalid UTF-8 response.");

        try
        {
            return JsonDocument.Parse(json);
        }
        catch (JsonException exception)
        {
            throw new PdfWorkspaceCoreException("Rust Core returned malformed JSON.", exception);
        }
    }

    private sealed record CoreRequest(
        [property: JsonPropertyName("action")] string Action,
        [property: JsonPropertyName("payload")] object Payload);
}

/// <summary>Represents an error returned by the native Rust Core or its ABI bridge.</summary>
public sealed class PdfWorkspaceCoreException : Exception
{
    /// <summary>Creates an exception for a native Core failure.</summary>
    public PdfWorkspaceCoreException(string message) : base(message) { }

    /// <summary>Creates an exception for a native Core failure with an inner cause.</summary>
    public PdfWorkspaceCoreException(string message, Exception innerException) : base(message, innerException) { }
}
