#ifndef PDF_WORKSPACE_CORE_H
#define PDF_WORKSPACE_CORE_H

#ifdef _WIN32
  #ifdef PDF_WORKSPACE_CORE_BUILD
    #define PW_CORE_API __declspec(dllexport)
  #else
    #define PW_CORE_API __declspec(dllimport)
  #endif
#else
  #define PW_CORE_API
#endif

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Returns a UTF-8 core-version string owned by the core.
 * Release it with pdf_workspace_core_string_free.
 */
PW_CORE_API char *pdf_workspace_core_version(void);

/*
 * Initializes the core-owned workspace directories beneath root_utf8.
 *
 * root_utf8 must be a NUL-terminated UTF-8 path.
 * Returns a UTF-8 JSON string:
 *   {"ok":true,"data":{...}}
 * or
 *   {"ok":false,"error":"..."}
 *
 * The returned string is owned by the core and must be released with
 * pdf_workspace_core_string_free.
 */
PW_CORE_API char *pdf_workspace_core_initialize_workspace_json(const char *root_utf8);

/* Releases a string returned by any PDF Workspace Core C ABI function. */
PW_CORE_API void pdf_workspace_core_string_free(char *value);

#ifdef __cplusplus
}
#endif

#endif
