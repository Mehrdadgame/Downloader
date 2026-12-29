#ifndef LINKHARBOR_CORE_H
#define LINKHARBOR_CORE_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Opaque handle to a running LinkHarbor Rust engine instance.
typedef struct EngineHandle EngineHandle;

/// Create a new engine instance persisting state under `state_dir`.
/// `config_json` is an optional JSON representation of `EngineConfig` (may be NULL).
/// Returns NULL on fatal initialization failure.
EngineHandle *lh_engine_new(const char *state_dir, const char *config_json);

/// Gracefully flush state and destroy the engine handle.
void lh_engine_free(EngineHandle *handle);

/// Free a UTF-8 JSON string returned by any `lh_*` function.
void lh_string_free(char *ptr);

/// Scan a webpage URL (or raw HTML/URL list when `options_json` includes `raw_html`)
/// and return JSON `{ "ok": true, "data": ScanResult }`.
char *lh_scan_page(EngineHandle *handle, const char *page_url, const char *options_json);

/// Concurrently probe an array of URLs (`["https://...", ...]`) using HEAD/Range
/// to discover exact file sizes, filenames, MIME types, and resumability.
char *lh_probe_links(EngineHandle *handle, const char *urls_json);

/// Enqueue one or more downloads (`EnqueueRequest` JSON) and return created items.
char *lh_enqueue_downloads(EngineHandle *handle, const char *request_json);

/// Control individual downloads.
char *lh_pause_download(EngineHandle *handle, const char *id);
char *lh_resume_download(EngineHandle *handle, const char *id);
char *lh_cancel_download(EngineHandle *handle, const char *id, bool delete_partial);
char *lh_retry_download(EngineHandle *handle, const char *id);
char *lh_remove_download(EngineHandle *handle, const char *id, bool delete_file);

/// Bulk controls.
char *lh_pause_all(EngineHandle *handle);
char *lh_resume_all(EngineHandle *handle);
char *lh_clear_completed(EngineHandle *handle);

/// Verify and persist SHA-256 checksum for a completed download.
char *lh_verify_sha256(EngineHandle *handle, const char *id);

/// Extract a completed archive (.zip, .tar, .tar.gz, .rar, .7z) into a folder using
/// explicit password candidates (manual password, source-page hints, and saved passwords).
char *lh_extract_archive(EngineHandle *handle, const char *request_json);

/// Replace an expired download URL (and optional fresh cookies) while preserving
/// existing partial file bytes and segment offsets, then queue it for immediate resume.
char *lh_refresh_download_url(
    EngineHandle *handle,
    const char *id,
    const char *new_url,
    const char *cookies
);

/// Update engine configuration (`EngineConfig` JSON).
char *lh_update_config(EngineHandle *handle, const char *config_json);

/// Retrieve a live snapshot of all downloads, speed metrics, and active config.
char *lh_snapshot(EngineHandle *handle);

/// Export download history as "json" or "csv".
char *lh_export_history(EngineHandle *handle, const char *format);

/// Flush state to disk before app exit.
char *lh_shutdown(EngineHandle *handle);

/// Check whether a string looks like an HTTP(S) URL suitable for clipboard suggestions.
bool lh_is_http_url(const char *candidate);

/// List files in a Hugging Face model repository (`{ "repo", "mirror?", "token?" }`).
char *lh_hf_list_files(EngineHandle *handle, const char *request_json);

/// Parse a `.torrent` file path or `magnet:?` URI natively in Rust.
char *lh_parse_torrent(const char *source);

/// Enqueue a `.torrent` file path or `magnet:?` URI using detected `aria2c`.
char *lh_enqueue_torrent(EngineHandle *handle, const char *request_json);

/// Probe a video/audio URL using `yt-dlp` to list available qualities.
char *lh_probe_media(const char *url);

/// Enqueue a video/audio download via `yt-dlp` (`{ "url", "title?", "format_id?", "audio_only?", "destination_dir?" }`).
char *lh_enqueue_media(EngineHandle *handle, const char *request_json);

/// Check availability of optional local engines (`aria2c`, `ytdlp`).
char *lh_tool_status(void);

#ifdef __cplusplus
}
#endif

#endif /* LINKHARBOR_CORE_H */
