use linkharbor_core::models::{
    EngineConfig, EnqueueItemInput, EnqueueRequest, FileCategory, ScanOptions,
};
use linkharbor_core::{create_engine, scraper};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_test_server(payload: Arc<Vec<u8>>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local_addr");

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let data = Arc::clone(&payload);
            tokio::spawn(async move {
                let mut req_buf = [0u8; 4096];
                let Ok(n) = socket.read(&mut req_buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("GET");
                let path = parts.next().unwrap_or("/");

                if path == "/page" {
                    let html = r#"<!doctype html>
                        <html>
                        <head><title>Test Downloads Page</title>
                        <link rel="stylesheet" href="/assets/style.css"></head>
                        <body>
                          <a href="/files/report.pdf">Annual Report</a>
                          <a href="/files/bundle.bin" download="bundle.bin">Bundle</a>
                          <a href="/about">About Us</a>
                          <img src="/images/pixel.png" alt="tracking">
                          <img srcset="/images/hero-400.jpg 400w, /images/hero-1200.jpg 1200w" alt="Hero">
                          <video src="/media/demo.mp4"></video>
                          <script>const backup = "https://example.com/archive.zip";</script>
                        </body>
                        </html>"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        html.len(),
                        html
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if path == "/files/bundle.bin" {
                    // Check Range header
                    let range_hdr = req
                        .lines()
                        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                        .and_then(|l| l.split_once(':').map(|(_, v)| v.trim().to_string()));

                    if method == "HEAD" {
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"bundle.bin\"\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            data.len()
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        return;
                    }

                    if let Some(rh) = range_hdr {
                        if let Some(spec) = rh.strip_prefix("bytes=") {
                            let (s, e) = spec.split_once('-').unwrap_or(("0", ""));
                            let start: usize = s.parse().unwrap_or(0);
                            let end: usize = if e.is_empty() {
                                data.len() - 1
                            } else {
                                e.parse::<usize>().unwrap_or(data.len() - 1).min(data.len() - 1)
                            };
                            let slice = &data[start..=end];
                            let resp = format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"bundle.bin\"\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                start,
                                end,
                                data.len(),
                                slice.len()
                            );
                            let _ = socket.write_all(resp.as_bytes()).await;
                            let _ = socket.write_all(slice).await;
                            return;
                        }
                    }

                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        data.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    let _ = socket.write_all(&data).await;
                    return;
                }

                let _ = socket
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
            });
        }
    });

    addr
}

#[test]
fn scraper_filters_assets_and_picks_best_srcset() {
    let html = r#"
        <html><head><link rel="stylesheet" href="/style.css"></head>
        <body>
            <a href="/docs/guide.pdf">Guide</a>
            <a href="/contact">Contact</a>
            <img src="/assets/pixel.png">
            <img srcset="/img/small.png 300w, /img/large.png 1600w">
            <audio src="/audio/track.mp3"></audio>
        </body></html>
    "#;
    let base = url::Url::parse("https://example.org/downloads/").expect("url");
    let mut warnings = Vec::new();
    let mut opts = ScanOptions::default();
    opts.include_images = true;
    let links = scraper::extract_from_html(html, Some(&base), &opts, &HashSet::new(), &mut warnings)
        .expect("extract");

    let urls: Vec<&str> = links.iter().map(|l| l.url.as_str()).collect();
    assert!(urls.contains(&"https://example.org/docs/guide.pdf"));
    assert!(urls.contains(&"https://example.org/img/large.png"));
    assert!(urls.contains(&"https://example.org/audio/track.mp3"));
    assert!(!urls.contains(&"https://example.org/style.css"));
    assert!(!urls.contains(&"https://example.org/contact"));
    assert!(!urls.contains(&"https://example.org/assets/pixel.png"));
    assert!(!urls.contains(&"https://example.org/img/small.png"));
}

#[test]
fn detects_js_pow_dlbox_and_prioritizes_fragment_links() {
    let gated_html = r#"
        <html><body>
          <img src="/uploads/banner.jpg">
          <section id="dlbox" class="dlbox-skeleton" data-pow="/assets/pow.js" aria-busy="true">
            <noscript><p>لینک‌های دانلود با جاوااسکریپت بارگذاری می‌شوند.</p></noscript>
          </section>
        </body></html>
    "#;
    let base = url::Url::parse("https://example.ir/post/1#dlbox").unwrap();
    let mut warnings = Vec::new();
    let (links, requires_browser, reason) = scraper::extract_from_html_detailed(
        gated_html,
        Some(&base),
        Some("dlbox"),
        &ScanOptions::default(),
        &HashSet::new(),
        &mut warnings,
    )
    .unwrap();
    assert!(links.is_empty(), "images must be hidden by default");
    assert!(requires_browser, "must detect JS/PoW gated dlbox");
    assert!(reason.is_some());

    // Static dlbox with split archives should rank #dlbox links first
    let static_html = r#"
        <html><body>
          <a href="/other/manual.pdf">Manual</a>
          <div id="dlbox">
            <a href="https://dl.example.ir/Game.part1.rar">دانلود بخش ۱</a>
            <a href="https://dl.example.ir/Game.part2.rar">دانلود بخش ۲</a>
            <a href="https://dl.example.ir/Game.7z.001">Volume 001</a>
          </div>
        </body></html>
    "#;
    let (static_links, req_browser2, _) = scraper::extract_from_html_detailed(
        static_html,
        Some(&base),
        Some("dlbox"),
        &ScanOptions::default(),
        &HashSet::new(),
        &mut warnings,
    )
    .unwrap();
    assert!(!req_browser2);
    assert_eq!(static_links.len(), 4);
    assert!(static_links[0].from_target_section);
    assert!(static_links[1].from_target_section);
    assert!(static_links[2].from_target_section);
    assert!(!static_links[3].from_target_section);
}

#[test]
fn end_to_end_scan_and_segmented_download_integrity() {
    let temp = TempDir::new().expect("tempdir");
    let state_dir = temp.path().join("state");
    let dl_dir = temp.path().join("dl");

    // 1.2 MiB deterministic binary payload (triggers 4-segment parallel download!)
    let mut payload = Vec::with_capacity(1_200_000);
    for i in 0..1_200_000u32 {
        payload.push((i.wrapping_mul(31).wrapping_add(17) & 0xFF) as u8);
    }
    let expected_sha = hex::encode(Sha256::digest(&payload));
    let payload_arc = Arc::new(payload);

    let cfg = EngineConfig {
        default_download_dir: dl_dir.to_string_lossy().to_string(),
        max_concurrent_downloads: 2,
        segments_per_download: 4,
        speed_limit_bps: 0,
        auto_categorize_folders: true,
        max_retries: 2,
        user_agent: "LinkHarborTest/1.0".to_string(),
        verify_checksum_on_complete: true,
        start_immediately: true,
        auto_extract_archives: false,
        delete_archive_after_extract: false,
        default_extract_dir: None,
        saved_passwords: Vec::new(),
        proxy_url: None,
        ai_bridge_enabled: false,
        ai_bridge_port: 47621,
        ai_bridge_token: String::new(),
    };

    let rt = tokio::runtime::Runtime::new().expect("rt");
    let addr = rt.block_on(spawn_test_server(payload_arc));

    let engine = create_engine(state_dir, Some(cfg)).expect("create engine");
    // Wait briefly via a second runtime call using reqwest from inside tests
    let page_url = format!("http://{}/page", addr);
    let scan_res = rt
        .block_on(scraper::scan_page(
            &reqwest::Client::new(),
            &page_url,
            &ScanOptions::default(),
            &HashSet::new(),
            "LinkHarborTest/1.0",
        ))
        .expect("scan");

    assert_eq!(scan_res.page_title.as_deref(), Some("Test Downloads Page"));
    assert!(scan_res.links.iter().any(|l| l.filename == "report.pdf" && l.category == FileCategory::Documents));
    assert!(scan_res.links.iter().any(|l| l.filename == "bundle.bin"));
    assert!(scan_res.links.iter().any(|l| l.filename == "demo.mp4" && l.category == FileCategory::Videos));
    assert!(scan_res.links.iter().any(|l| l.filename == "archive.zip" && l.category == FileCategory::Archives));

    // Now test FFI handle directly to verify the C ABI path works identically to Swift
    let state_c = std::ffi::CString::new(temp.path().join("ffi-state").to_string_lossy().to_string()).unwrap();
    let cfg_json = serde_json::to_string(&EngineConfig {
        default_download_dir: dl_dir.to_string_lossy().to_string(),
        max_concurrent_downloads: 2,
        segments_per_download: 4,
        speed_limit_bps: 0,
        auto_categorize_folders: true,
        max_retries: 2,
        user_agent: "LinkHarborTest/1.0".to_string(),
        verify_checksum_on_complete: true,
        start_immediately: true,
        auto_extract_archives: false,
        delete_archive_after_extract: false,
        default_extract_dir: None,
        saved_passwords: Vec::new(),
        proxy_url: None,
        ai_bridge_enabled: false,
        ai_bridge_port: 47621,
        ai_bridge_token: String::new(),
    })
    .unwrap();
    let cfg_c = std::ffi::CString::new(cfg_json).unwrap();
    let handle = linkharbor_core::lh_engine_new(state_c.as_ptr(), cfg_c.as_ptr());
    assert!(!handle.is_null());

    let bundle_url = format!("http://{}/files/bundle.bin", addr);
    let enq = EnqueueRequest {
        items: vec![EnqueueItemInput {
            url: bundle_url,
            filename: Some("bundle.bin".to_string()),
            source_page: Some(page_url),
            category: Some(FileCategory::Software),
            expected_size: None,
            content_type: None,
            password_hints: Vec::new(),
            cookies: None,
            referer: None,
            custom_headers: None,
            expected_sha256: None,
            source_label: None,
        }],
        destination_dir: None,
        start_paused: false,
        auto_categorize: Some(true),
    };
    let enq_c = std::ffi::CString::new(serde_json::to_string(&enq).unwrap()).unwrap();
    let raw_enq = linkharbor_core::lh_enqueue_downloads(handle, enq_c.as_ptr());
    let enq_str = unsafe { std::ffi::CStr::from_ptr(raw_enq).to_string_lossy().into_owned() };
    linkharbor_core::lh_string_free(raw_enq);
    assert!(enq_str.contains("\"ok\":true"), "enqueue failed: {}", enq_str);

    // Poll snapshot until completed (max 15s)
    let mut completed_sha: Option<String> = None;
    let mut seg_count = 0usize;
    let mut saved_path = String::new();
    for _ in 0..150 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let raw_snap = linkharbor_core::lh_snapshot(handle);
        let snap_str = unsafe { std::ffi::CStr::from_ptr(raw_snap).to_string_lossy().into_owned() };
        linkharbor_core::lh_string_free(raw_snap);
        let parsed: serde_json::Value = serde_json::from_str(&snap_str).unwrap();
        let item = &parsed["data"]["items"][0];
        if item["status"] == "completed" {
            completed_sha = item["sha256"].as_str().map(|s| s.to_string());
            seg_count = item["segments"].as_array().map(|a| a.len()).unwrap_or(0);
            saved_path = item["save_path"].as_str().unwrap_or("").to_string();
            break;
        }
        assert_ne!(item["status"], "failed", "download failed: {}", item);
    }

    assert_eq!(seg_count, 4, "expected 4 parallel segments");
    assert_eq!(completed_sha.as_deref(), Some(expected_sha.as_str()));
    assert!(std::path::Path::new(&saved_path).exists());

    // Ensure duplicate guard catches the URL on rescan
    let raw_url = format!("http://{}/page", addr);
    let url_c = std::ffi::CString::new(raw_url).unwrap();
    let opts_c = std::ffi::CString::new("{}").unwrap();
    let raw_scan = linkharbor_core::lh_scan_page(handle, url_c.as_ptr(), opts_c.as_ptr());
    let scan_str = unsafe { std::ffi::CStr::from_ptr(raw_scan).to_string_lossy().into_owned() };
    linkharbor_core::lh_string_free(raw_scan);
    let scan_json: serde_json::Value = serde_json::from_str(&scan_str).unwrap();
    let links = scan_json["data"]["links"].as_array().unwrap();
    let bundle_entry = links.iter().find(|l| l["filename"] == "bundle.bin").unwrap();
    assert_eq!(bundle_entry["is_duplicate"], true);

    linkharbor_core::lh_engine_free(handle);
    drop(engine);
}

#[test]
fn dynamic_work_stealing_large_file_integrity() {
    // 5.5 MiB payload with 4 workers -> guarantees dynamic work-stealing path if any segment lags
    let temp = TempDir::new().expect("tempdir");
    let dl_dir = temp.path().join("dl");
    let size = 5_500_000usize;
    let mut payload = Vec::with_capacity(size);
    for i in 0..size {
        payload.push(((i as u32).wrapping_mul(131).wrapping_add(7) & 0xFF) as u8);
    }
    let expected_sha = hex::encode(Sha256::digest(&payload));
    let payload_arc = Arc::new(payload);

    let rt = tokio::runtime::Runtime::new().expect("rt");
    let addr = rt.block_on(async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else { break; };
                let data = Arc::clone(&payload_arc);
                tokio::spawn(async move {
                    let mut req_buf = [0u8; 4096];
                    let Ok(n) = socket.read(&mut req_buf).await else { return; };
                    if n == 0 { return; }
                    let req = String::from_utf8_lossy(&req_buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let method = first_line.split_whitespace().next().unwrap_or("GET");
                    if method == "HEAD" {
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            data.len()
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        return;
                    }
                    let range_hdr = req
                        .lines()
                        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                        .and_then(|l| l.split_once(':').map(|(_, v)| v.trim().to_string()));
                    let (start, end) = if let Some(spec) = range_hdr.as_deref().and_then(|r| r.strip_prefix("bytes=")) {
                        let (s, e) = spec.split_once('-').unwrap_or(("0", ""));
                        let st: usize = s.parse().unwrap_or(0);
                        let en: usize = if e.is_empty() { data.len() - 1 } else { e.parse::<usize>().unwrap_or(data.len() - 1).min(data.len() - 1) };
                        (st, en)
                    } else {
                        (0, data.len() - 1)
                    };
                    let slice = &data[start..=end];
                    let hdr = format!(
                        "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        start, end, data.len(), slice.len()
                    );
                    if socket.write_all(hdr.as_bytes()).await.is_err() { return; }
                    // Intentionally stall the first segment slightly so fast workers steal its tail!
                    if start == 0 {
                        let chunk = 64 * 1024;
                        let mut pos = 0;
                        while pos < slice.len() {
                            let end_c = (pos + chunk).min(slice.len());
                            if socket.write_all(&slice[pos..end_c]).await.is_err() { return; }
                            pos = end_c;
                            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                        }
                    } else {
                        let _ = socket.write_all(slice).await;
                    }
                });
            }
        });
        addr
    });

    let state_c = std::ffi::CString::new(temp.path().join("state").to_string_lossy().to_string()).unwrap();
    let cfg_json = serde_json::to_string(&EngineConfig {
        default_download_dir: dl_dir.to_string_lossy().to_string(),
        max_concurrent_downloads: 2,
        segments_per_download: 4,
        speed_limit_bps: 0,
        auto_categorize_folders: false,
        max_retries: 2,
        user_agent: "LinkHarborTest/1.0".to_string(),
        verify_checksum_on_complete: true,
        start_immediately: true,
        auto_extract_archives: false,
        delete_archive_after_extract: false,
        default_extract_dir: None,
        saved_passwords: Vec::new(),
        proxy_url: None,
        ai_bridge_enabled: false,
        ai_bridge_port: 47621,
        ai_bridge_token: String::new(),
    }).unwrap();
    let cfg_c = std::ffi::CString::new(cfg_json).unwrap();
    let handle = linkharbor_core::lh_engine_new(state_c.as_ptr(), cfg_c.as_ptr());
    assert!(!handle.is_null());

    let enq = EnqueueRequest {
        items: vec![EnqueueItemInput {
            url: format!("http://{}/large.bin", addr),
            filename: Some("large.bin".to_string()),
            source_page: None,
            category: Some(FileCategory::Software),
            expected_size: None,
            content_type: None,
            password_hints: Vec::new(),
            cookies: None,
            referer: None,
            custom_headers: None,
            expected_sha256: None,
            source_label: None,
        }],
        destination_dir: None,
        start_paused: false,
        auto_categorize: Some(false),
    };
    let enq_c = std::ffi::CString::new(serde_json::to_string(&enq).unwrap()).unwrap();
    let raw_enq = linkharbor_core::lh_enqueue_downloads(handle, enq_c.as_ptr());
    linkharbor_core::lh_string_free(raw_enq);

    let mut completed_sha: Option<String> = None;
    let mut final_seg_count = 0usize;
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(80));
        let raw = linkharbor_core::lh_snapshot(handle);
        let s = unsafe { std::ffi::CStr::from_ptr(raw).to_string_lossy().into_owned() };
        linkharbor_core::lh_string_free(raw);
        let json: serde_json::Value = serde_json::from_str(&s).unwrap();
        let item = &json["data"]["items"][0];
        if item["status"] == "completed" {
            completed_sha = item["sha256"].as_str().map(|x| x.to_string());
            final_seg_count = item["segments"].as_array().map(|a| a.len()).unwrap_or(0);
            break;
        }
        assert_ne!(item["status"], "failed", "large download failed: {}", item);
    }
    assert_eq!(completed_sha.as_deref(), Some(expected_sha.as_str()));
    assert!(final_seg_count >= 4, "expected at least 4 segments, got {}", final_seg_count);
    linkharbor_core::lh_engine_free(handle);
}

#[test]
fn extracts_password_hints_and_decrypts_zip_archive() {
    // 1. Verify password hint detection across Persian, English, and domain hints
    let html = r#"
        <html><body>
          <p>پسورد فایل: www.myportal.ir</p>
          <p>Password: SecretZip42!</p>
        </body></html>
    "#;
    let base = url::Url::parse("https://www.example-site.ir/post/99").unwrap();
    let hints = scraper::extract_password_hints(html, Some(&base));
    assert!(hints.contains(&"www.myportal.ir".to_string()), "hints: {:?}", hints);
    assert!(hints.contains(&"SecretZip42!".to_string()), "hints: {:?}", hints);
    assert!(hints.contains(&"www.example-site.ir".to_string()), "hints: {:?}", hints);

    // 2. Create a password-protected AES-256 ZIP in pure Rust (works identically on macOS, Windows, and Linux!)
    let temp = TempDir::new().expect("tempdir");
    let zip_path = temp.path().join("secret.zip");
    {
        use std::io::Write;
        let file = std::fs::File::create(&zip_path).expect("create zip");
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .with_aes_encryption(zip::AesMode::Aes256, "www.myportal.ir");
        zw.start_file("hello.txt", opts).expect("start file");
        zw.write_all(b"Salam LinkHarbor!").expect("write entry");
        zw.finish().expect("finish zip");
    }

    // Wrong hints -> must report needs_password = true
    let out_wrong = temp.path().join("out_wrong");
    let res_wrong = linkharbor_core::archiver::extract_archive(
        &zip_path,
        Some(&out_wrong),
        None,
        &["wrong-pass".to_string()],
        &[],
        false,
    );
    assert!(!res_wrong.success);
    assert!(res_wrong.needs_password);

    // Matching page hint -> must decrypt & extract cleanly into folder!
    let out_ok = temp.path().join("out_ok");
    let res_ok = linkharbor_core::archiver::extract_archive(
        &zip_path,
        Some(&out_ok),
        None,
        &hints,
        &[],
        false,
    );
    assert!(res_ok.success, "extract failed: {:?}", res_ok);
    assert_eq!(res_ok.used_password.as_deref(), Some("www.myportal.ir"));
    assert_eq!(res_ok.files_count, 1);
    let extracted_dir = std::path::PathBuf::from(res_ok.extracted_path.unwrap());
    let text = std::fs::read_to_string(extracted_dir.join("hello.txt")).expect("read extracted");
    assert_eq!(text, "Salam LinkHarbor!");
}

#[test]
fn detects_index_of_and_pagination_urls() {
    let dir_html = r#"
        <html><head><title>Index of /releases/</title></head>
        <body><h1>Index of /releases/</h1><pre>
        <a href="?C=N;O=D">Name</a>
        <a href="../">Parent Directory</a>
        <a href="app-1.0.dmg">app-1.0.dmg</a>
        <a href="notes.tar.gz">notes.tar.gz</a>
        <a href="subfolder/">subfolder/</a>
        </pre></body></html>
    "#;
    let base = url::Url::parse("https://files.example.org/releases/").unwrap();
    assert!(scraper::is_directory_index_html(dir_html));
    let dir_links = scraper::extract_directory_index_links(dir_html, &base, &HashSet::new());
    let names: Vec<&str> = dir_links.iter().map(|l| l.filename.as_str()).collect();
    assert_eq!(names, vec!["app-1.0.dmg", "notes.tar.gz"]);

    let page_html = r#"
        <html><body>
          <a href="/list?page=2" rel="next">Next</a>
          <a href="https://other.org/list?page=3">External</a>
        </body></html>
    "#;
    let list_base = url::Url::parse("https://files.example.org/list").unwrap();
    let nexts = scraper::discover_pagination_urls(page_html, &list_base, Some("files.example.org"));
    assert_eq!(nexts.len(), 1);
    assert_eq!(nexts[0].as_str(), "https://files.example.org/list?page=2");
}

#[test]
fn mcp_path_safety_and_authenticated_bridge() {
    use linkharbor_core::mcp_bridge;
    #[cfg(unix)]
    {
        assert!(mcp_bridge::validate_safe_destination("/etc/passwd", "/tmp").is_err());
        assert!(mcp_bridge::validate_safe_destination("/tmp/../etc", "/tmp").is_err());
        assert!(mcp_bridge::validate_safe_destination("/tmp/lh_safe_test", "/tmp").is_ok());
    }
    #[cfg(windows)]
    {
        assert!(mcp_bridge::validate_safe_destination(r"C:\Windows\System32", r"C:\Temp").is_err());
        assert!(mcp_bridge::validate_safe_destination(r"C:\Program Files\Test", r"C:\Temp").is_err());
        assert!(mcp_bridge::validate_safe_destination(r"C:\Temp\..\Windows", r"C:\Temp").is_err());
        assert!(mcp_bridge::validate_safe_destination(r"C:\Temp\lh_safe_test", r"C:\Temp").is_ok());
    }
    assert!(mcp_bridge::validate_safe_destination("~/.ssh/id_rsa", "/tmp").is_err());
    assert!(mcp_bridge::secure_eq("abc123", "abc123"));
    assert!(!mcp_bridge::secure_eq("abc123", "abc124"));

    // Start engine with live AI/MCP bridge enabled on ephemeral port 0
    let temp = TempDir::new().expect("tempdir");
    let state_dir = temp.path().join("state");
    let cfg = EngineConfig {
        default_download_dir: temp.path().join("dl").to_string_lossy().to_string(),
        max_concurrent_downloads: 2,
        segments_per_download: 2,
        speed_limit_bps: 0,
        auto_categorize_folders: true,
        max_retries: 1,
        user_agent: "LinkHarborTest/1.2".to_string(),
        verify_checksum_on_complete: true,
        start_immediately: true,
        auto_extract_archives: false,
        delete_archive_after_extract: false,
        default_extract_dir: None,
        saved_passwords: Vec::new(),
        proxy_url: None,
        ai_bridge_enabled: true,
        ai_bridge_port: 0,
        ai_bridge_token: "test_secret_token_1234567890".to_string(),
    };
    let engine = create_engine(state_dir.clone(), Some(cfg)).expect("create engine");
    std::thread::sleep(std::time::Duration::from_millis(120));
    let info_bytes = std::fs::read(state_dir.join(mcp_bridge::BRIDGE_INFO_FILE)).expect("bridge info");
    let info: mcp_bridge::BridgeInfo = serde_json::from_slice(&info_bytes).expect("parse info");

    let rt = tokio::runtime::Runtime::new().unwrap();
    let client = reqwest::Client::new();
    let url = format!("http://{}:{}/mcp/call", info.host, info.port);

    // 1. Missing/wrong token must return 401
    let unauth = rt
        .block_on(client.post(&url).header("Authorization", "Bearer wrong").json(&serde_json::json!({"name":"list_downloads","arguments":{}})).send())
        .unwrap();
    assert_eq!(unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 2. Valid token returns tool result cleanly
    let ok_resp: serde_json::Value = rt.block_on(async {
        client
            .post(&url)
            .header("Authorization", format!("Bearer {}", info.token))
            .json(&serde_json::json!({"name":"list_downloads","arguments":{"status":"all"}}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    });
    assert_eq!(ok_resp["ok"], true);
    assert_eq!(ok_resp["data"]["items"].as_array().unwrap().len(), 0);
    drop(engine);
}
