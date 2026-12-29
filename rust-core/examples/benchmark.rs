use linkharbor_core::create_engine;
use linkharbor_core::models::{DownloadStatus, EngineConfig, EnqueueItemInput, EnqueueRequest, FileCategory};
use sha2::{Digest, Sha256};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_local_server(payload: Arc<Vec<u8>>) -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { break };
            let data = Arc::clone(&payload);
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let Ok(n) = socket.read(&mut buf).await else { return };
                if n == 0 { return; }
                let req = String::from_utf8_lossy(&buf[..n]);
                let method = req.lines().next().unwrap_or("").split_whitespace().next().unwrap_or("GET");
                if method == "HEAD" {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        data.len()
                    );
                    let _ = socket.write_all(hdr.as_bytes()).await;
                    return;
                }
                let range = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                    .and_then(|l| l.split_once(':').map(|(_, v)| v.trim().to_string()));
                let (start, end, partial) = if let Some(spec) = range.as_deref().and_then(|r| r.strip_prefix("bytes=")) {
                    let (s, e) = spec.split_once('-').unwrap_or(("0", ""));
                    let st = s.parse::<usize>().unwrap_or(0);
                    let en = if e.is_empty() { data.len() - 1 } else { e.parse::<usize>().unwrap_or(data.len() - 1).min(data.len() - 1) };
                    (st, en, true)
                } else {
                    (0, data.len() - 1, false)
                };
                let slice = &data[start..=end];
                let hdr = if partial {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        start, end, data.len(), slice.len()
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        slice.len()
                    )
                };
                if socket.write_all(hdr.as_bytes()).await.is_ok() {
                    let _ = socket.write_all(slice).await;
                }
            });
        }
    });
    addr
}

fn sha256_file(path: &std::path::Path) -> String {
    let bytes = std::fs::read(path).expect("read file");
    hex::encode(Sha256::digest(&bytes))
}

fn bench_curl(url: &str, out_path: &std::path::Path) -> (f64, u64, String) {
    let start = Instant::now();
    let status = Command::new("curl")
        .args(["-sSL", "--fail", "-o", &out_path.to_string_lossy(), url])
        .status()
        .expect("run curl");
    assert!(status.success(), "curl failed for {}", url);
    let elapsed = start.elapsed().as_secs_f64();
    let size = std::fs::metadata(out_path).expect("meta").len();
    let sha = sha256_file(out_path);
    let _ = std::fs::remove_file(out_path);
    (elapsed, size, sha)
}

fn bench_linkharbor(url: &str, segments: usize) -> (f64, u64, usize, String) {
    let tmp = TempDir::new().expect("tmp");
    let cfg = EngineConfig {
        default_download_dir: tmp.path().join("dl").to_string_lossy().into_owned(),
        max_concurrent_downloads: 1,
        segments_per_download: segments,
        speed_limit_bps: 0,
        auto_categorize_folders: false,
        max_retries: 2,
        user_agent: "LinkHarborBench/1.3".to_string(),
        verify_checksum_on_complete: false,
        start_immediately: true,
        auto_extract_archives: false,
        delete_archive_after_extract: false,
        default_extract_dir: None,
        saved_passwords: Vec::new(),
        proxy_url: None,
        ai_bridge_enabled: false,
        ai_bridge_port: 0,
        ai_bridge_token: String::new(),
    };
    let engine = create_engine(tmp.path().join("state"), Some(cfg)).expect("engine");
    let mgr = engine.manager();
    let rt = engine.runtime_handle().clone();

    let start = Instant::now();
    let created = rt
        .block_on(mgr.enqueue(EnqueueRequest {
            items: vec![EnqueueItemInput {
                url: url.to_string(),
                filename: Some("bench.bin".to_string()),
                source_page: None,
                category: Some(FileCategory::Other),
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
        }))
        .expect("enqueue");
    let id = created[0].id.clone();

    let (elapsed, size, segs, sha) = loop {
        std::thread::sleep(Duration::from_millis(10));
        let snap = rt.block_on(mgr.snapshot());
        let item = snap.items.iter().find(|i| i.id == id).expect("item");
        if item.status == DownloadStatus::Completed {
            let secs = start.elapsed().as_secs_f64();
            let sha = item.sha256.clone().unwrap_or_else(|| sha256_file(std::path::Path::new(&item.save_path)));
            break (secs, item.total_bytes.unwrap_or(item.downloaded_bytes), item.segments.len().max(1), sha);
        }
        assert_ne!(item.status, DownloadStatus::Failed, "download failed: {:?}", item.error_message);
    };
    let _ = &sha;
    let verified_sha = sha256_file(std::path::Path::new(&rt.block_on(mgr.snapshot()).items.iter().find(|i| i.id == id).unwrap().save_path));
    engine.shutdown_sync();
    (elapsed, size, segs, verified_sha)
}

fn print_row(label: &str, secs: f64, bytes: u64, segs: usize, ok: bool) {
    let mib = bytes as f64 / (1024.0 * 1024.0);
    let mibs = mib / secs.max(0.0001);
    println!("| {:<22} | {:>4} | {:>7.2} s | {:>9.1} MiB/s | {} |", label, segs, secs, mibs, if ok { "OK" } else { "MISMATCH" });
}

fn main() {
    let tmp = TempDir::new().expect("tmp");

    // 1) Local 256 MiB loopback ceiling benchmark (exercises full 32x work-stealing + disk + SHA-256)
    let size = 256 * 1024 * 1024usize;
    let payload = vec![0x5Au8; size];
    let expected_local_sha = hex::encode(Sha256::digest(&payload));
    let payload_arc = Arc::new(payload);
    let rt = tokio::runtime::Runtime::new().expect("rt");
    let addr = rt.block_on(spawn_local_server(payload_arc));
    let local_url = format!("http://{}/256m.bin", addr);

    println!("## Local Loopback (256 MiB, zero network limit — pure download throughput)");
    println!("| Tool                   | Segs | Time      | Throughput      | SHA-256 |");
    println!("| ---------------------- | ---- | --------- | --------------- | ------- |");
    let (cs, cb, csha) = bench_curl(&local_url, &tmp.path().join("curl_local.bin"));
    print_row("curl (single stream)", cs, cb, 1, csha == expected_local_sha);
    for segs in [1usize, 8, 16, 32] {
        let (s, b, used, sha) = bench_linkharbor(&local_url, segs);
        print_row(&format!("LinkHarbor ({}x)", segs), s, b, used, sha == expected_local_sha);
    }

    // 2) Real-world public HTTPS benchmark (tries reliable 100 MiB Range-capable mirrors)
    let candidates = [
        "https://cachefly.cachefly.net/100mb.test",
        "https://proof.ovh.net/files/100Mb.dat",
    ];
    let mut public_url_opt = None;
    for cand in candidates {
        let ok = Command::new("curl")
            .args(["-sIL", "--fail", "--max-time", "10", cand])
            .output()
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("accept-ranges: bytes"))
            .unwrap_or(false);
        if ok {
            public_url_opt = Some(cand);
            break;
        }
    }
    if let Some(public_url) = public_url_opt {
        println!("\n## Public HTTPS ({} — 100 MiB)", public_url);
        println!("| Tool                   | Segs | Time      | Throughput      | SHA-256 |");
        println!("| ---------------------- | ---- | --------- | --------------- | ------- |");
        let (pcs, pcb, pcsha) = bench_curl(public_url, &tmp.path().join("curl_pub.bin"));
        print_row("curl (single stream)", pcs, pcb, 1, true);
        println!("  (reference SHA-256: {})", pcsha);
        for segs in [1usize, 4, 8, 16] {
            let (s, b, used, sha) = bench_linkharbor(public_url, segs);
            print_row(&format!("LinkHarbor ({}x)", segs), s, b, used, sha == pcsha);
        }
    } else {
        println!("\n(Public HTTPS mirror unreachable; local ceiling benchmark completed.)");
    }
}
