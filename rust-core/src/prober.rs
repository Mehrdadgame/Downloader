use crate::models::ProbeInfo;
use crate::utils::{filename_from_url, parse_content_disposition};
use futures_util::stream::{self, StreamExt};
use reqwest::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG,
    LAST_MODIFIED, RANGE, USER_AGENT,
};
use reqwest::Client;
use std::time::Duration;

/// Probe a single URL using HEAD, falling back to GET Range: bytes=0-0 when servers reject HEAD or hide length.
pub async fn probe_url(client: &Client, url: &str, user_agent: &str) -> ProbeInfo {
    probe_url_with_headers(client, url, user_agent, None, None).await
}

pub async fn probe_url_with_headers(
    client: &Client,
    url: &str,
    user_agent: &str,
    cookies: Option<&str>,
    referer: Option<&str>,
) -> ProbeInfo {
    let timeout = Duration::from_secs(12);

    let mut head_req = client.head(url).header(USER_AGENT, user_agent).timeout(timeout);
    if let Some(c) = cookies.filter(|s| !s.trim().is_empty()) {
        head_req = head_req.header(reqwest::header::COOKIE, c);
    }
    if let Some(r) = referer.filter(|s| !s.trim().is_empty()) {
        head_req = head_req.header(reqwest::header::REFERER, r);
    }
    let head_attempt = head_req.send().await;

    if let Ok(resp) = head_attempt {
        let status = resp.status();
        if status.is_success() {
            let final_url = resp.url().to_string();
            let ct = header_str(&resp, CONTENT_TYPE);
            let cd = header_str(&resp, CONTENT_DISPOSITION);
            let ar = header_str(&resp, ACCEPT_RANGES)
                .map(|v| v.to_ascii_lowercase().contains("bytes"))
                .unwrap_or(false);
            let etag = header_str(&resp, ETAG);
            let last_modified = header_str(&resp, LAST_MODIFIED);
            let len = header_str(&resp, CONTENT_LENGTH)
                .and_then(|v| v.parse::<u64>().ok())
                .or_else(|| resp.content_length());
            let filename = cd
                .as_deref()
                .and_then(parse_content_disposition)
                .unwrap_or_else(|| filename_from_url(&final_url, ct.as_deref()));

            // If HEAD gave size and range info, we're done! Otherwise do a quick 1-byte Range GET.
            if len.is_some() && ar {
                return ProbeInfo {
                    url: url.to_string(),
                    final_url: Some(final_url),
                    filename: Some(filename),
                    content_type: ct,
                    total_bytes: len,
                    accepts_ranges: true,
                    status_code: Some(status.as_u16()),
                    reachable: true,
                    error: None,
                    etag,
                    last_modified,
                };
            }
            if let Some(range_info) = try_range_probe(client, &final_url, user_agent, timeout, cookies, referer).await {
                return ProbeInfo {
                    url: url.to_string(),
                    final_url: range_info.final_url.or(Some(final_url)),
                    filename: range_info.filename.or(Some(filename)),
                    content_type: range_info.content_type.or(ct),
                    total_bytes: range_info.total_bytes.or(len),
                    accepts_ranges: range_info.accepts_ranges || ar,
                    status_code: range_info.status_code.or(Some(status.as_u16())),
                    reachable: true,
                    error: None,
                    etag: range_info.etag.or(etag),
                    last_modified: range_info.last_modified.or(last_modified),
                };
            }
            return ProbeInfo {
                url: url.to_string(),
                final_url: Some(final_url),
                filename: Some(filename),
                content_type: ct,
                total_bytes: len,
                accepts_ranges: ar,
                status_code: Some(status.as_u16()),
                reachable: true,
                error: None,
                etag,
                last_modified,
            };
        }
    }

    // Fallback: GET Range: bytes=0-0 (handles servers rejecting HEAD with 403/405/501)
    if let Some(info) = try_range_probe(client, url, user_agent, timeout, cookies, referer).await {
        return info;
    }

    ProbeInfo {
        url: url.to_string(),
        final_url: None,
        filename: None,
        content_type: None,
        total_bytes: None,
        accepts_ranges: false,
        status_code: None,
        reachable: false,
        error: Some("Could not probe URL (HEAD/Range failed)".to_string()),
        etag: None,
        last_modified: None,
    }
}

async fn try_range_probe(
    client: &Client,
    url: &str,
    user_agent: &str,
    timeout: Duration,
    cookies: Option<&str>,
    referer: Option<&str>,
) -> Option<ProbeInfo> {
    let mut req = client
        .get(url)
        .header(USER_AGENT, user_agent)
        .header(RANGE, "bytes=0-0")
        .timeout(timeout);
    if let Some(c) = cookies.filter(|s| !s.trim().is_empty()) {
        req = req.header(reqwest::header::COOKIE, c);
    }
    if let Some(r) = referer.filter(|s| !s.trim().is_empty()) {
        req = req.header(reqwest::header::REFERER, r);
    }
    let resp = req.send().await.ok()?;
    let status = resp.status();
    if !status.is_success() {
        return Some(ProbeInfo {
            url: url.to_string(),
            final_url: Some(resp.url().to_string()),
            filename: None,
            content_type: header_str(&resp, CONTENT_TYPE),
            total_bytes: None,
            accepts_ranges: false,
            status_code: Some(status.as_u16()),
            reachable: false,
            error: Some(format!("HTTP {}", status)),
            etag: None,
            last_modified: None,
        });
    }
    let final_url = resp.url().to_string();
    let ct = header_str(&resp, CONTENT_TYPE);
    let cd = header_str(&resp, CONTENT_DISPOSITION);
    let cr = header_str(&resp, CONTENT_RANGE);
    let etag = header_str(&resp, ETAG);
    let last_modified = header_str(&resp, LAST_MODIFIED);
    let accepts_ranges = status == reqwest::StatusCode::PARTIAL_CONTENT
        || header_str(&resp, ACCEPT_RANGES)
            .map(|v| v.to_ascii_lowercase().contains("bytes"))
            .unwrap_or(false);
    let total_bytes = cr
        .as_deref()
        .and_then(parse_total_from_content_range)
        .or_else(|| {
            if status == reqwest::StatusCode::OK {
                header_str(&resp, CONTENT_LENGTH).and_then(|v| v.parse::<u64>().ok())
            } else {
                None
            }
        });
    let filename = cd
        .as_deref()
        .and_then(parse_content_disposition)
        .unwrap_or_else(|| filename_from_url(&final_url, ct.as_deref()));
    // Explicitly drop body without downloading rest of file
    drop(resp);

    Some(ProbeInfo {
        url: url.to_string(),
        final_url: Some(final_url),
        filename: Some(filename),
        content_type: ct,
        total_bytes,
        accepts_ranges,
        status_code: Some(status.as_u16()),
        reachable: true,
        error: None,
        etag,
        last_modified,
    })
}

pub async fn probe_many(
    client: &Client,
    urls: Vec<String>,
    user_agent: &str,
    concurrency: usize,
) -> Vec<ProbeInfo> {
    let ua = user_agent.to_string();
    stream::iter(urls)
        .map(|u| {
            let c = client.clone();
            let ua_inner = ua.clone();
            async move { probe_url(&c, &u, &ua_inner).await }
        })
        .buffer_unordered(concurrency.clamp(1, 16))
        .collect()
        .await
}

fn header_str(resp: &reqwest::Response, name: reqwest::header::HeaderName) -> Option<String> {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

/// Parse `bytes 0-0/12345` -> Some(12345).
pub fn parse_total_from_content_range(header_val: &str) -> Option<u64> {
    let (_, total_part) = header_val.rsplit_once('/')?;
    let trimmed = total_part.trim();
    if trimmed == "*" {
        return None;
    }
    trimmed.parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_range_total() {
        assert_eq!(parse_total_from_content_range("bytes 0-0/1048576"), Some(1_048_576));
        assert_eq!(parse_total_from_content_range("bytes 0-100/*"), None);
    }
}
