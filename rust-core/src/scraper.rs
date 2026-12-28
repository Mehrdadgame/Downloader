use crate::models::{ScanOptions, ScanResult, ScannedLink};
use crate::utils::{
    canonical_url, classify_category, extension_from_url, filename_from_url,
    has_downloadable_extension, is_page_asset,
};
use once_cell::sync::Lazy;
use regex::Regex;
use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::HashSet;
use std::time::Duration;
use url::Url;

static SEL_TITLE: Lazy<Selector> = Lazy::new(|| Selector::parse("title").expect("selector"));
static SEL_A: Lazy<Selector> = Lazy::new(|| Selector::parse("a[href]").expect("selector"));
static SEL_IMG: Lazy<Selector> = Lazy::new(|| Selector::parse("img").expect("selector"));
static SEL_VIDEO: Lazy<Selector> = Lazy::new(|| Selector::parse("video").expect("selector"));
static SEL_AUDIO: Lazy<Selector> = Lazy::new(|| Selector::parse("audio").expect("selector"));
static SEL_SOURCE: Lazy<Selector> = Lazy::new(|| Selector::parse("source").expect("selector"));
static SEL_LINK: Lazy<Selector> = Lazy::new(|| Selector::parse("link[href]").expect("selector"));
static SEL_META: Lazy<Selector> =
    Lazy::new(|| Selector::parse("meta[content]").expect("selector"));
static SEL_EMBED: Lazy<Selector> =
    Lazy::new(|| Selector::parse("embed[src], object[data]").expect("selector"));
static SEL_SCRIPT: Lazy<Selector> = Lazy::new(|| Selector::parse("script").expect("selector"));
static SEL_STYLE: Lazy<Selector> = Lazy::new(|| Selector::parse("style").expect("selector"));

static RE_CSS_URL: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"(?i)url\(\s*['"]?([^'")\s]+)['"]?\s*\)"#).expect("regex"));
static RE_ABS_URL: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"https?://[^\s"'<>\\)\]]+"#).expect("regex"));
static RE_PASSWORD_HINT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)(?:پسورد\s*(?:فایل|عبور|آرشیو|فشرده|استخراج)?|رمز\s*(?:فایل|عبور|آرشیو|فشرده|استخراج)?|کلمه\s*عبور|archive\s*pass(?:word)?|unzip\s*pass(?:word)?|password|passwort|mot\s*de\s*passe|解压密码|密码)\s*[:：\-=]\s*([^\s"'<>|]{3,80})"#)
        .expect("password regex")
});

pub async fn scan_page(
    client: &Client,
    page_url: &str,
    options: &ScanOptions,
    existing_urls: &HashSet<String>,
    default_ua: &str,
) -> Result<ScanResult, String> {
    let mut warnings = Vec::new();
    let trimmed_input = page_url.trim();

    // Case 1: User provided raw HTML or multi-line URL list directly.
    if let Some(ref raw_html) = options.raw_html {
        let base_url = Url::parse(trimmed_input).ok();
        let target_fragment = base_url
            .as_ref()
            .and_then(|u| u.fragment())
            .map(|f| f.trim().to_string())
            .filter(|f| !f.is_empty());
        let (mut links, requires_browser, gate_reason) = extract_from_html_detailed(
            raw_html,
            base_url.as_ref(),
            target_fragment.as_deref(),
            options,
            existing_urls,
            &mut warnings,
        )?;
        let title = extract_title(raw_html);
        let detected_passwords = extract_password_hints(raw_html, base_url.as_ref());
        apply_post_filters(&mut links, options, &mut warnings);
        return Ok(ScanResult {
            source_url: trimmed_input.to_string(),
            page_title: title,
            total_found: links.len(),
            links,
            warnings,
            requires_browser,
            gate_reason,
            target_fragment,
            detected_passwords,
            pages_scanned: 1,
            is_directory_index: is_directory_index_html(raw_html),
        });
    }

    // Check if the input itself contains multiple URLs (batch paste mode).
    let lines: Vec<&str> = trimmed_input
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() > 1 {
        let mut seen = HashSet::new();
        let mut links = Vec::new();
        for line in lines {
            for cap in RE_ABS_URL.find_iter(line) {
                let u = cap.as_str().trim_end_matches([',', '.', ';', ')']);
                push_candidate(
                    u,
                    None,
                    None,
                    "batch_paste",
                    options,
                    existing_urls,
                    &mut seen,
                    &mut links,
                    false,
                    false,
                );
            }
        }
        apply_post_filters(&mut links, options, &mut warnings);
        return Ok(ScanResult {
            source_url: "batch".to_string(),
            page_title: Some(format!("{} pasted URLs", links.len())),
            total_found: links.len(),
            links,
            warnings,
            requires_browser: false,
            gate_reason: None,
            target_fragment: None,
            detected_passwords: Vec::new(),
            pages_scanned: 1,
            is_directory_index: false,
        });
    }

    let parsed_url =
        Url::parse(trimmed_input).map_err(|e| format!("Invalid URL '{}': {}", trimmed_input, e))?;
    if !matches!(parsed_url.scheme(), "http" | "https") {
        return Err("Only http:// and https:// URLs are supported.".to_string());
    }
    let target_fragment = parsed_url
        .fragment()
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty());

    let ua = options
        .user_agent
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_ua);
    let timeout = Duration::from_secs(options.timeout_seconds.unwrap_or(25).clamp(5, 120));
    let max_pages = options.max_pages.unwrap_or(1).clamp(1, 10);

    let mut visited_pages: HashSet<String> = HashSet::new();
    let mut queue: std::collections::VecDeque<Url> = std::collections::VecDeque::new();
    queue.push_back(parsed_url.clone());

    let origin_host = parsed_url.host_str().map(|h| h.to_ascii_lowercase());
    let mut all_links: Vec<ScannedLink> = Vec::new();
    let mut seen_link_urls: HashSet<String> = HashSet::new();
    let mut all_passwords: Vec<String> = Vec::new();
    let mut seen_pw: HashSet<String> = HashSet::new();
    let mut first_title: Option<String> = None;
    let mut first_final_url: Option<Url> = None;
    let mut any_requires_browser = false;
    let mut first_gate_reason: Option<String> = None;
    let mut pages_scanned = 0usize;
    let mut is_dir_index = false;

    while let Some(next_url) = queue.pop_front() {
        if pages_scanned >= max_pages {
            break;
        }
        let canon_page = canonical_url(next_url.as_str());
        if !visited_pages.insert(canon_page) {
            continue;
        }
        if pages_scanned > 0 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        let mut req = client
            .get(next_url.clone())
            .header(reqwest::header::USER_AGENT, ua)
            .header(
                reqwest::header::ACCEPT,
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .timeout(timeout);
        if let Some(c) = options.cookies.as_deref().filter(|s| !s.trim().is_empty()) {
            req = req.header(reqwest::header::COOKIE, c);
        }
        if let Some(r) = options.referer.as_deref().filter(|s| !s.trim().is_empty()) {
            req = req.header(reqwest::header::REFERER, r);
        }

        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                if pages_scanned == 0 {
                    return Err(format!("Failed to fetch page: {}", e));
                }
                warnings.push(format!("Stopped pagination at {}: {}", next_url, e));
                break;
            }
        };

        let status = resp.status();
        if !status.is_success() {
            if pages_scanned == 0 {
                return Err(format!("Server returned HTTP {} for page", status));
            }
            warnings.push(format!("Pagination page {} returned HTTP {}", next_url, status));
            break;
        }

        let final_url = resp.url().clone();
        if first_final_url.is_none() {
            first_final_url = Some(final_url.clone());
        }
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let content_length = resp.content_length();
        let cd_name = resp
            .headers()
            .get(reqwest::header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(crate::utils::parse_content_disposition);

        // Case 2: The pasted link is itself a direct downloadable file (not HTML).
        let ct_lower = content_type.to_ascii_lowercase();
        let is_html = ct_lower.is_empty()
            || ct_lower.contains("text/html")
            || ct_lower.contains("application/xhtml+xml");
        if !is_html && pages_scanned == 0 {
            let filename = cd_name
                .unwrap_or_else(|| filename_from_url(final_url.as_str(), Some(&content_type)));
            let ext = crate::utils::extension_of(&filename)
                .or_else(|| extension_from_url(final_url.as_str()));
            let category = classify_category(ext.as_deref(), Some(&content_type));
            let is_dup = existing_urls.contains(&canonical_url(final_url.as_str()));
            return Ok(ScanResult {
                source_url: final_url.to_string(),
                page_title: Some(filename.clone()),
                total_found: 1,
                links: vec![ScannedLink {
                    url: final_url.to_string(),
                    filename,
                    extension: ext,
                    category,
                    link_text: None,
                    source_kind: "direct_file".to_string(),
                    size_bytes: content_length,
                    content_type: if content_type.is_empty() {
                        None
                    } else {
                        Some(content_type)
                    },
                    accepts_ranges: None,
                    is_duplicate: is_dup,
                    is_asset_like: false,
                    from_target_section: false,
                }],
                warnings,
                requires_browser: false,
                gate_reason: None,
                target_fragment,
                detected_passwords: Vec::new(),
                pages_scanned: 1,
                is_directory_index: false,
            });
        }
        if !is_html {
            continue;
        }

        pages_scanned += 1;
        let bytes = read_limited_bytes(resp, 12 * 1024 * 1024).await?;
        let html = String::from_utf8_lossy(&bytes).into_owned();
        if first_title.is_none() {
            first_title = extract_title(&html);
        }
        let page_is_dir = is_directory_index_html(&html);
        if page_is_dir {
            is_dir_index = true;
        }

        let (page_links, req_b, gate_r) = if page_is_dir {
            (
                extract_directory_index_links(&html, &final_url, existing_urls),
                false,
                None,
            )
        } else {
            extract_from_html_detailed(
                &html,
                Some(&final_url),
                if pages_scanned == 1 { target_fragment.as_deref() } else { None },
                options,
                existing_urls,
                &mut warnings,
            )?
        };

        if pages_scanned == 1 {
            any_requires_browser = req_b;
            first_gate_reason = gate_r;
        }

        for link in page_links {
            let ck = canonical_url(&link.url);
            if !options.deduplicate || seen_link_urls.insert(ck) {
                all_links.push(link);
            }
        }
        for pw in extract_password_hints(&html, Some(&final_url)) {
            if seen_pw.insert(pw.clone()) {
                all_passwords.push(pw);
            }
        }

        // Queue pagination "next" links on the same origin when max_pages > 1
        if pages_scanned < max_pages && !page_is_dir {
            for next in discover_pagination_urls(&html, &final_url, origin_host.as_deref()) {
                let nc = canonical_url(next.as_str());
                if !visited_pages.contains(&nc) {
                    queue.push_back(next);
                }
            }
        }
    }

    apply_post_filters(&mut all_links, options, &mut warnings);

    let mut source_url_out = first_final_url.unwrap_or(parsed_url).to_string();
    if let Some(ref frag) = target_fragment {
        if !source_url_out.contains('#') {
            source_url_out.push('#');
            source_url_out.push_str(frag);
        }
    }

    Ok(ScanResult {
        source_url: source_url_out,
        page_title: first_title,
        total_found: all_links.len(),
        links: all_links,
        warnings,
        requires_browser: any_requires_browser,
        gate_reason: first_gate_reason,
        target_fragment,
        detected_passwords: all_passwords,
        pages_scanned,
        is_directory_index: is_dir_index,
    })
}

async fn read_limited_bytes(mut resp: reqwest::Response, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Failed reading response body: {}", e))?
    {
        if buf.len() + chunk.len() > max_bytes {
            let remaining = max_bytes.saturating_sub(buf.len());
            buf.extend_from_slice(&chunk[..remaining]);
            break;
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

fn extract_title(html: &str) -> Option<String> {
    let doc = Html::parse_document(html);
    doc.select(&SEL_TITLE)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn extract_from_html(
    html: &str,
    base_url: Option<&Url>,
    options: &ScanOptions,
    existing_urls: &HashSet<String>,
    warnings: &mut Vec<String>,
) -> Result<Vec<ScannedLink>, String> {
    let (links, _, _) =
        extract_from_html_detailed(html, base_url, None, options, existing_urls, warnings)?;
    Ok(links)
}

pub fn extract_from_html_detailed(
    html: &str,
    base_url: Option<&Url>,
    target_fragment: Option<&str>,
    options: &ScanOptions,
    existing_urls: &HashSet<String>,
    warnings: &mut Vec<String>,
) -> Result<(Vec<ScannedLink>, bool, Option<String>), String> {
    let doc = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    // 0. Detect JS-rendered / Proof-of-Work / anti-bot gated download containers (never bypassed!).
    let (requires_browser, gate_reason) = detect_dynamic_or_gated_dlbox(&doc, html, target_fragment);

    // 0b. If the URL includes a #fragment (e.g. #dlbox), collect links inside that element first
    // so genuine download links appear at the very top!
    if let Some(frag) = target_fragment {
        let escaped = frag.replace('"', "").replace('\\', "");
        if !escaped.is_empty() {
            if let Ok(sel_frag) = Selector::parse(&format!("[id=\"{}\"]", escaped)) {
                if let Some(section_el) = doc.select(&sel_frag).next() {
                    let section_html = section_el.html();
                    let section_doc = Html::parse_fragment(&section_html);
                    for el in section_doc.select(&SEL_A) {
                        let text = clean_text(&el.text().collect::<String>());
                        let download_attr = el.value().attr("download");
                        let has_download_attr = download_attr.is_some();
                        let forced_name = download_attr
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(crate::utils::sanitize_filename);
                        for attr in ["href", "data-href", "data-url", "data-download"] {
                            if let Some(val) = el.value().attr(attr) {
                                push_candidate(
                                    val,
                                    base_url,
                                    forced_name.as_deref(),
                                    if has_download_attr { "a_download" } else { "anchor" },
                                    options,
                                    existing_urls,
                                    &mut seen,
                                    &mut out,
                                    has_download_attr,
                                    true,
                                );
                                if let Some(last) = out.last_mut() {
                                    if last.link_text.is_none() && !text.is_empty() {
                                        last.link_text = Some(text.clone());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 1. Anchor links (<a href=...> and data-href/data-url/data-download)
    for el in doc.select(&SEL_A) {
        let text = clean_text(&el.text().collect::<String>());
        let download_attr = el.value().attr("download");
        let has_download_attr = download_attr.is_some();
        let forced_name = download_attr
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(crate::utils::sanitize_filename);
        let source_kind = if has_download_attr {
            "a_download"
        } else {
            "anchor"
        };
        for attr in ["href", "data-href", "data-url", "data-download"] {
            if let Some(href) = el.value().attr(attr) {
                push_candidate(
                    href,
                    base_url,
                    forced_name.as_deref(),
                    source_kind,
                    options,
                    existing_urls,
                    &mut seen,
                    &mut out,
                    has_download_attr,
                    false,
                );
                if let Some(last) = out.last_mut() {
                    if last.link_text.is_none() && !text.is_empty() {
                        last.link_text = Some(text.clone());
                    }
                }
            }
        }
    }

    // 2. Images (<img src=... srcset=... data-src=...>)
    if options.include_images || options.include_page_assets {
        for el in doc.select(&SEL_IMG) {
            let alt = el
                .value()
                .attr("alt")
                .map(clean_text)
                .filter(|s| !s.is_empty());
            for attr in ["src", "data-src", "data-original", "data-lazy-src"] {
                if let Some(val) = el.value().attr(attr) {
                    push_candidate(
                        val,
                        base_url,
                        None,
                        "image",
                        options,
                        existing_urls,
                        &mut seen,
                        &mut out,
                        false,
                        false,
                    );
                    if let Some(last) = out.last_mut() {
                        if last.link_text.is_none() {
                            last.link_text = alt.clone();
                        }
                    }
                }
            }
            if let Some(srcset) = el.value().attr("srcset") {
                if let Some(best) = pick_largest_srcset(srcset) {
                    push_candidate(
                        best,
                        base_url,
                        None,
                        "image_srcset",
                        options,
                        existing_urls,
                        &mut seen,
                        &mut out,
                        false,
                        false,
                    );
                    if let Some(last) = out.last_mut() {
                        if last.link_text.is_none() {
                            last.link_text = alt.clone();
                        }
                    }
                }
            }
        }
    }

    // 3. Video / Audio / Source elements
    for el in doc.select(&SEL_VIDEO) {
        if let Some(src) = el.value().attr("src") {
            push_candidate(src, base_url, None, "video", options, existing_urls, &mut seen, &mut out, true, false);
        }
        if options.include_images {
            if let Some(poster) = el.value().attr("poster") {
                push_candidate(poster, base_url, None, "video_poster", options, existing_urls, &mut seen, &mut out, false, false);
            }
        }
    }
    for el in doc.select(&SEL_AUDIO) {
        if let Some(src) = el.value().attr("src") {
            push_candidate(src, base_url, None, "audio", options, existing_urls, &mut seen, &mut out, true, false);
        }
    }
    for el in doc.select(&SEL_SOURCE) {
        if let Some(src) = el.value().attr("src") {
            push_candidate(src, base_url, None, "media_source", options, existing_urls, &mut seen, &mut out, true, false);
        }
        if let Some(srcset) = el.value().attr("srcset") {
            if let Some(best) = pick_largest_srcset(srcset) {
                push_candidate(best, base_url, None, "source_srcset", options, existing_urls, &mut seen, &mut out, false, false);
            }
        }
    }

    // 4. Embedded objects (<embed>, <object>)
    for el in doc.select(&SEL_EMBED) {
        if let Some(src) = el.value().attr("src").or_else(|| el.value().attr("data")) {
            push_candidate(src, base_url, None, "embed", options, existing_urls, &mut seen, &mut out, true, false);
        }
    }

    // 5. OpenGraph / Twitter meta media (only when images/assets enabled for image metas)
    for el in doc.select(&SEL_META) {
        let key = el
            .value()
            .attr("property")
            .or_else(|| el.value().attr("name"))
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_img_meta = matches!(key.as_str(), "og:image" | "twitter:image");
        let is_media_meta = matches!(key.as_str(), "og:video" | "og:audio" | "og:video:url");
        if is_media_meta || (is_img_meta && (options.include_images || options.include_page_assets)) {
            if let Some(content) = el.value().attr("content") {
                push_candidate(content, base_url, None, "meta_media", options, existing_urls, &mut seen, &mut out, false, false);
            }
        }
    }

    // 6. <link href> assets (only when include_page_assets is enabled)
    if options.include_page_assets {
        for el in doc.select(&SEL_LINK) {
            let rel = el.value().attr("rel").unwrap_or("").to_ascii_lowercase();
            let kind = if rel.contains("stylesheet") {
                "link_stylesheet"
            } else if rel.contains("icon") {
                "link_icon"
            } else {
                "link"
            };
            if let Some(href) = el.value().attr("href") {
                push_candidate(href, base_url, None, kind, options, existing_urls, &mut seen, &mut out, false, false);
            }
        }
        // Inline <style> url(...) references
        for el in doc.select(&SEL_STYLE) {
            let css = el.text().collect::<String>();
            for caps in RE_CSS_URL.captures_iter(&css) {
                if let Some(m) = caps.get(1) {
                    push_candidate(m.as_str(), base_url, None, "css_url", options, existing_urls, &mut seen, &mut out, false, false);
                }
            }
        }
    }

    // 7. Embedded direct file URLs inside JSON-LD / inline <script> blocks
    let mut script_hits = 0usize;
    for el in doc.select(&SEL_SCRIPT) {
        let text = el.text().collect::<String>();
        if text.is_empty() || text.len() > 250_000 {
            continue;
        }
        for m in RE_ABS_URL.find_iter(&text) {
            let raw = m.as_str().trim_end_matches([',', '.', ';', ')', '}', ']']);
            let ext = extension_from_url(raw);
            if has_downloadable_extension(ext.as_deref()) {
                let cat = classify_category(ext.as_deref(), None);
                if cat == crate::models::FileCategory::Images && !options.include_images && !options.include_page_assets {
                    continue;
                }
                push_candidate(raw, base_url, None, "script_url", options, existing_urls, &mut seen, &mut out, false, false);
                script_hits += 1;
                if script_hits > 300 {
                    warnings.push("Truncated script URL scan after 300 matches.".to_string());
                    break;
                }
            }
        }
    }

    // Smart ordering: target #section links first, then direct downloadable files, then media, then assets.
    out.sort_by_key(|l| {
        let section_rank = if l.from_target_section { 0 } else { 1 };
        let direct_rank = if l.is_asset_like {
            3
        } else if matches!(l.source_kind.as_str(), "a_download" | "video" | "audio" | "media_source") {
            0
        } else if has_downloadable_extension(l.extension.as_deref()) {
            1
        } else {
            2
        };
        (section_rank, direct_rank, l.category as u8)
    });

    Ok((out, requires_browser, gate_reason))
}

/// Detect download boxes or pages that require JavaScript or an interactive human verification gate.
/// Never attempts to solve, compute, or bypass any gate.
fn detect_dynamic_or_gated_dlbox(
    doc: &Html,
    raw_html: &str,
    target_fragment: Option<&str>,
) -> (bool, Option<String>) {
    let lower = raw_html.to_ascii_lowercase();

    // Check explicit anti-bot / PoW attributes on download boxes or page root
    let has_pow_gate = lower.contains("data-pow=")
        || lower.contains("pow.js")
        || lower.contains("cf-turnstile")
        || lower.contains("g-recaptcha")
        || lower.contains("h-captcha")
        || lower.contains("altcha-widget")
        || lower.contains("challenge-platform");

    if has_pow_gate {
        return (
            true,
            Some("This page protects its download links with JavaScript / an interactive verification check. Open it in the built-in browser to load and view the links yourself.".to_string()),
        );
    }

    // Check target fragment (e.g., #dlbox) for JS-only placeholder / skeleton / noscript message
    let mut section_selectors = vec!["#dlbox", ".dlbox-skeleton", "#download-box", ".download-box"];
    let custom_frag_sel;
    if let Some(frag) = target_fragment {
        let clean = frag.replace('"', "").replace('\\', "");
        if !clean.is_empty() {
            custom_frag_sel = format!("[id=\"{}\"]", clean);
            section_selectors.insert(0, &custom_frag_sel);
        }
    }
    for sel_str in section_selectors {
        if let Ok(sel) = Selector::parse(sel_str) {
            if let Some(el) = doc.select(&sel).next() {
                let frag_html = el.html().to_ascii_lowercase();
                let frag_text = el.text().collect::<String>();
                let looks_skeleton = el.value().attr("aria-busy") == Some("true")
                    || frag_html.contains("skeleton")
                    || frag_html.contains("noscript")
                    || frag_text.contains("جاوااسکریپت")
                    || frag_text.to_ascii_lowercase().contains("javascript");
                // Count direct downloadable links inside the section
                let sub = Html::parse_fragment(&el.html());
                let direct_count = sub
                    .select(&SEL_A)
                    .filter_map(|a| a.value().attr("href"))
                    .filter(|h| has_downloadable_extension(extension_from_url(h).as_deref()))
                    .count();
                if direct_count == 0 && looks_skeleton {
                    return (
                        true,
                        Some("The download box on this page is loaded dynamically with JavaScript. Open it in the built-in browser to reveal and extract the links.".to_string()),
                    );
                }
            }
        }
    }

    (false, None)
}

#[allow(clippy::too_many_arguments)]
fn push_candidate(
    raw: &str,
    base_url: Option<&Url>,
    forced_filename: Option<&str>,
    source_kind: &str,
    options: &ScanOptions,
    existing_urls: &HashSet<String>,
    seen: &mut HashSet<String>,
    out: &mut Vec<ScannedLink>,
    force_keep: bool,
    from_target_section: bool,
) {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with("javascript:")
        || trimmed.starts_with("mailto:")
        || trimmed.starts_with("tel:")
        || trimmed.starts_with("data:")
        || trimmed.starts_with("blob:")
    {
        return;
    }

    let resolved = if let Ok(abs) = Url::parse(trimmed) {
        abs
    } else if let Some(base) = base_url {
        match base.join(trimmed) {
            Ok(joined) => joined,
            Err(_) => return,
        }
    } else {
        return;
    };

    if !matches!(resolved.scheme(), "http" | "https") || resolved.host_str().is_none() {
        return;
    }

    let canonical = canonical_url(resolved.as_str());
    if options.deduplicate && !seen.insert(canonical.clone()) {
        return;
    }

    let filename = forced_filename
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| filename_from_url(resolved.as_str(), None));
    let ext = crate::utils::extension_of(&filename)
        .or_else(|| extension_from_url(resolved.as_str()));
    let asset_like = is_page_asset(resolved.as_str(), ext.as_deref(), source_kind);

    if asset_like && !options.include_page_assets && !force_keep {
        return;
    }

    // For generic <a> links without file extensions, skip unless user requested page assets
    // or the URL explicitly carries a downloadable hint.
    let looks_file = has_downloadable_extension(ext.as_deref());
    let category = classify_category(ext.as_deref(), None);

    // Skip images unless user explicitly enabled include_images or include_page_assets
    // (unless directly forced by a `download` attribute or inside the target #section).
    if category == crate::models::FileCategory::Images
        && !options.include_images
        && !options.include_page_assets
        && !force_keep
    {
        return;
    }

    let looks_download_query = resolved.path().to_ascii_lowercase().contains("/download")
        || resolved
            .host_str()
            .map(|h| {
                let hl = h.to_ascii_lowercase();
                hl.starts_with("dl.") || hl.starts_with("dl1.") || hl.starts_with("dl2.") || hl.starts_with("dl3.") || hl.starts_with("cdn.")
            })
            .unwrap_or(false)
        || resolved
            .query()
            .map(|q| {
                let ql = q.to_ascii_lowercase();
                ql.contains("download=") || ql.contains("attachment") || ql.contains("file=")
            })
            .unwrap_or(false);

    if source_kind == "anchor"
        && !looks_file
        && !looks_download_query
        && !options.include_page_assets
        && !force_keep
        && !from_target_section
    {
        return;
    }

    let is_duplicate = existing_urls.contains(&canonical);

    out.push(ScannedLink {
        url: resolved.to_string(),
        filename,
        extension: ext,
        category,
        link_text: None,
        source_kind: source_kind.to_string(),
        size_bytes: None,
        content_type: None,
        accepts_ranges: None,
        is_duplicate,
        is_asset_like: asset_like,
        from_target_section,
    });
}

fn apply_post_filters(
    links: &mut Vec<ScannedLink>,
    options: &ScanOptions,
    warnings: &mut Vec<String>,
) {
    if let Some(ref cats) = options.categories {
        if !cats.is_empty() {
            links.retain(|l| cats.contains(&l.category));
        }
    }
    if let Some(ref pat) = options.regex_filter {
        let p = pat.trim();
        if !p.is_empty() {
            match Regex::new(p) {
                Ok(re) => {
                    links.retain(|l| {
                        re.is_match(&l.url)
                            || re.is_match(&l.filename)
                            || l.link_text.as_deref().map(|t| re.is_match(t)).unwrap_or(false)
                    });
                }
                Err(e) => {
                    warnings.push(format!("Invalid regex filter '{}': {}", p, e));
                }
            }
        }
    }
}

fn pick_largest_srcset(srcset: &str) -> Option<&str> {
    let mut best_url: Option<&str> = None;
    let mut best_score: f64 = -1.0;
    for candidate in srcset.split(',') {
        let parts: Vec<&str> = candidate.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let u = parts[0];
        let score = if parts.len() >= 2 {
            let desc = parts[1].to_ascii_lowercase();
            if let Some(w) = desc.strip_suffix('w') {
                w.parse::<f64>().unwrap_or(1.0)
            } else if let Some(x) = desc.strip_suffix('x') {
                x.parse::<f64>().unwrap_or(1.0) * 1000.0
            } else {
                1.0
            }
        } else {
            1.0
        };
        if score >= best_score {
            best_score = score;
            best_url = Some(u);
        }
    }
    best_url
}

fn clean_text(raw: &str) -> String {
    let joined = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > 120 {
        joined.chars().take(120).collect::<String>() + "…"
    } else {
        joined
    }
}

/// Extract explicitly printed archive passwords from page text + source domain hints.
pub fn extract_password_hints(html: &str, base_url: Option<&Url>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push = |raw: &str| {
        let trimmed = raw
            .trim()
            .trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | ',' | ';' | '(' | ')' | '[' | ']'));
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.len() >= 3
            && trimmed.len() <= 80
            && !matches!(lower.as_str(), "none" | "null" | "true" | "false" | "text" | "password" | "ندارد")
            && !lower.contains("function")
            && seen.insert(trimmed.to_string())
        {
            out.push(trimmed.to_string());
        }
    };

    // Visible text extraction (avoids matching JS/CSS source code keywords)
    let doc = Html::parse_document(html);
    let visible_text: String = doc
        .select(&Selector::parse("body").expect("body selector"))
        .next()
        .map(|b| b.text().collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| html.to_string());

    let mut added = 0usize;
    for caps in RE_PASSWORD_HINT.captures_iter(&visible_text) {
        if let Some(m) = caps.get(1) {
            push(m.as_str());
            added += 1;
            if added >= 8 {
                break;
            }
        }
    }

    // Add source site domain hints (common convention on download portals)
    if let Some(u) = base_url {
        if let Some(host) = u.host_str() {
            let clean_host = host.to_ascii_lowercase();
            if clean_host != "local.html" && clean_host != "127.0.0.1" && clean_host != "localhost" {
                let bare = clean_host.strip_prefix("www.").unwrap_or(&clean_host);
                push(&format!("www.{}", bare));
                push(bare);
            }
        }
    }

    out
}

/// Recognize Apache / Nginx / lighttpd `Index of /...` directory listings.
pub fn is_directory_index_html(html: &str) -> bool {
    let low = html.to_ascii_lowercase();
    (low.contains("<title>index of ") || low.contains("<h1>index of "))
        && (low.contains("parent directory") || low.contains("<pre>") || low.contains("?c=n;o=d"))
}

/// Extract all downloadable file links from an `Index of /...` directory page, skipping parent/sort/subdirs.
pub fn extract_directory_index_links(
    html: &str,
    base_url: &Url,
    existing_urls: &HashSet<String>,
) -> Vec<ScannedLink> {
    let doc = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for el in doc.select(&SEL_A) {
        let Some(href) = el.value().attr("href") else { continue };
        let trimmed = href.trim();
        let text = el.text().collect::<String>().trim().to_ascii_lowercase();
        if trimmed.is_empty()
            || trimmed.starts_with('?')
            || trimmed.starts_with('#')
            || trimmed == "../"
            || trimmed == "/"
            || trimmed.ends_with('/')
            || text.contains("parent directory")
        {
            continue;
        }
        let Ok(resolved) = base_url.join(trimmed) else { continue };
        if !matches!(resolved.scheme(), "http" | "https") { continue }
        let canon = canonical_url(resolved.as_str());
        if !seen.insert(canon.clone()) { continue }
        let filename = filename_from_url(resolved.as_str(), None);
        let ext = crate::utils::extension_of(&filename).or_else(|| extension_from_url(resolved.as_str()));
        let category = classify_category(ext.as_deref(), None);
        let is_duplicate = existing_urls.contains(&canon);
        out.push(ScannedLink {
            url: resolved.to_string(),
            filename,
            extension: ext,
            category,
            link_text: Some("Directory File".to_string()),
            source_kind: "directory_index".to_string(),
            size_bytes: None,
            content_type: None,
            accepts_ranges: None,
            is_duplicate,
            is_asset_like: false,
            from_target_section: true,
        });
    }
    out
}

/// Discover same-origin pagination links (`rel="next"`, `?page=N`, `/page/N`, Next/بعدی).
pub fn discover_pagination_urls(html: &str, base_url: &Url, origin_host: Option<&str>) -> Vec<Url> {
    let doc = Html::parse_document(html);
    let mut found = Vec::new();
    let mut seen = HashSet::new();

    for el in doc.select(&SEL_A) {
        let Some(href) = el.value().attr("href") else { continue };
        let rel = el.value().attr("rel").unwrap_or("").to_ascii_lowercase();
        let text = el.text().collect::<String>().trim().to_ascii_lowercase();
        let is_next = rel.contains("next")
            || text == "next"
            || text == "next page"
            || text == "بعدی"
            || text == "صفحه بعد"
            || text == "›"
            || text == "»";
        let looks_page_param = href.contains("page=") || href.contains("/page/");
        if !is_next && !looks_page_param {
            continue;
        }
        let Ok(mut resolved) = base_url.join(href.trim()) else { continue };
        resolved.set_fragment(None);
        if !matches!(resolved.scheme(), "http" | "https") { continue }
        if origin_host.is_some()
            && resolved.host_str().map(|h| h.to_ascii_lowercase()).as_deref() != origin_host
        {
            continue;
        }
        let s = resolved.to_string();
        if s != base_url.as_str() && seen.insert(s) {
            found.push(resolved);
            if found.len() >= 4 {
                break;
            }
        }
    }
    found
}
