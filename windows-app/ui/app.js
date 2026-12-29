(() => {
  const invoke = window.__TAURI__?.core?.invoke
    ? window.__TAURI__.core.invoke
    : async () => { throw new Error("Tauri backend unavailable"); };

  const state = {
    snapshot: { items: [], global_speed_bps: 0, active_count: 0, queued_count: 0, paused_count: 0, completed_count: 0, failed_count: 0, total_downloaded_bytes: 0, config: {} },
    filter: "all",
    selectedId: null,
    search: "",
    showInspector: true,
    expandedGroups: new Set(),
    speedHistory: new Array(32).fill(0),
    scanResult: null,
    enabledExts: new Set(),
    selectedUrls: new Set(),
    refreshTargetId: null,
    bridgeInfo: null,
    lang: detectDefaultLang(),
    theme: localStorage.getItem("lh_theme") || "dark",
    accent: localStorage.getItem("lh_accent") || "teal"
  };

  function detectDefaultLang() {
    const saved = localStorage.getItem("lh_lang");
    if (saved && window.LH_I18N[saved]) return saved;
    const sys = (navigator.language || "en").slice(0, 2).toLowerCase();
    return window.LH_I18N[sys] ? sys : "en";
  }

  const t = (k) => (window.LH_I18N[state.lang]?.[k] ?? window.LH_I18N.en[k] ?? k);
  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;" }[c]));

  function fmtBytes(n) {
    const v = Number(n || 0);
    if (v <= 0) return "0 B";
    const u = ["B", "KB", "MB", "GB", "TB"];
    const i = Math.min(u.length - 1, Math.floor(Math.log(v) / Math.log(1024)));
    return (v / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1) + " " + u[i];
  }
  const fmtSpeed = (bps) => fmtBytes(bps) + "/s";
  const fmtEta = (s) => {
    if (!s || !isFinite(s) || s <= 0) return "";
    if (s < 60) return `${Math.ceil(s)}s`;
    if (s < 3600) return `${Math.floor(s/60)}m ${Math.floor(s%60)}s`;
    return `${Math.floor(s/3600)}h ${Math.floor((s%3600)/60)}m`;
  };

  function applyPrefs() {
    const dict = window.LH_I18N[state.lang] || window.LH_I18N.en;
    document.documentElement.dir = dict.rtl ? "rtl" : "ltr";
    document.documentElement.lang = state.lang;
    const resolvedTheme = state.theme === "system"
      ? (window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark")
      : state.theme;
    document.documentElement.dataset.theme = resolvedTheme;
    document.documentElement.dataset.accent = state.accent;
    document.querySelectorAll("[data-i18n]").forEach((el) => { el.textContent = t(el.dataset.i18n); });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });
    document.querySelectorAll("[data-accent-pick]").forEach((el) => {
      el.classList.toggle("active", el.dataset.accentPick === state.accent);
    });
  }

  let toastTimer = null;
  function toast(msg) {
    const el = document.getElementById("toast");
    el.textContent = msg;
    el.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), 2600);
  }

  const openModal = (id) => document.getElementById(id).classList.remove("hidden");
  const closeModal = (id) => document.getElementById(id).classList.add("hidden");

  function catGlyph(cat) {
    return ({ videos: "▶", audio: "♪", images: "▣", documents: "▤", archives: "◫", software: "◆", code: "</>", other: "●" }[cat] || "●");
  }

  function groupKey(filename) {
    const m1 = filename.match(/^(.*)\.part\d+\.rar$/i);
    if (m1) return m1[1] + ".rar";
    const m2 = filename.match(/^(.*)\.\d{3}$/i);
    if (m2) return m2[1];
    return null;
  }

  function filteredItems() {
    const q = state.search.trim().toLowerCase();
    return (state.snapshot.items || []).filter((it) => {
      let ok = true;
      if (state.filter === "active") ok = it.status === "downloading" || it.status === "connecting";
      else if (state.filter === "queued") ok = it.status === "queued";
      else if (state.filter === "paused") ok = it.status === "paused";
      else if (state.filter === "completed") ok = it.status === "completed";
      else if (state.filter === "failed") ok = it.status === "failed" || it.status === "canceled";
      else if (state.filter.startsWith("cat:")) ok = it.category === state.filter.slice(4);
      if (!ok) return false;
      if (!q) return true;
      return it.filename.toLowerCase().includes(q) || it.url.toLowerCase().includes(q);
    });
  }

  function renderSparkline() {
    const arr = state.speedHistory;
    const maxV = Math.max(1024, ...arr);
    const pts = arr.map((v, i) => {
      const x = (i / (arr.length - 1)) * 200;
      const y = 30 - (v / maxV) * 26;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    });
    document.getElementById("spark-line").setAttribute("d", "M" + pts.join(" L"));
    document.getElementById("spark-fill").setAttribute("d", `M0,32 L${pts.join(" L")} L200,32 Z`);
  }

  function renderCounts() {
    const items = state.snapshot.items || [];
    const set = (id, n) => { document.getElementById(id).textContent = n > 0 ? String(n) : (id === "cnt-all" ? "0" : ""); };
    set("cnt-all", items.length);
    set("cnt-active", state.snapshot.active_count || 0);
    set("cnt-queued", state.snapshot.queued_count || 0);
    set("cnt-paused", state.snapshot.paused_count || 0);
    set("cnt-completed", state.snapshot.completed_count || 0);
    set("cnt-failed", state.snapshot.failed_count || 0);
    const cats = ["videos", "audio", "images", "documents", "archives", "software", "code", "other"];
    for (const c of cats) set("cnt-" + c, items.filter((i) => i.category === c).length);
    document.getElementById("bw-speed").textContent = fmtSpeed(state.snapshot.global_speed_bps || 0);
    document.getElementById("bw-total").textContent = fmtBytes(state.snapshot.total_downloaded_bytes || 0);
    const lim = state.snapshot.config?.speed_limit_bps || 0;
    document.getElementById("bw-limit").textContent = lim > 0 ? fmtSpeed(lim) : t("unlimited");
    renderSparkline();
  }

  function statusPill(status) {
    const map = {
      downloading: ["pill-teal", "Downloading"], connecting: ["pill-teal", "Connecting"],
      queued: ["pill-gray", t("queued")], paused: ["pill-amber", t("paused")],
      completed: ["pill-green", t("completed")], failed: ["pill-red", t("failed")],
      canceled: ["pill-gray", "Canceled"]
    };
    const [cls, label] = map[status] || ["pill-gray", status];
    return `<span class="pill ${cls}">${esc(label)}</span>`;
  }

  function renderRow(it) {
    const total = it.total_bytes || 0;
    const pct = total > 0 ? Math.min(100, Math.round((it.downloaded_bytes / total) * 100)) : (it.status === "completed" ? 100 : 0);
    const segs = it.segments?.length || 1;
    const sel = it.id === state.selectedId ? "selected" : "";
    const host = (() => { try { return new URL(it.url).host; } catch { return ""; } })();
    const aiBadge = it.source_label === "AI" ? `<span class="pill pill-ai">✦ AI</span>` : "";
    const rightTxt = it.status === "completed"
      ? (it.sha256 ? "✓ SHA-256" : fmtBytes(it.downloaded_bytes))
      : (it.status === "downloading" ? `${fmtSpeed(it.speed_bps)} ${fmtEta(it.eta_seconds)}` : (it.error_message ? "!" : ""));
    const actions = it.status === "completed"
      ? `<button class="btn-icon" data-act="open" data-id="${esc(it.id)}" title="Open">↗</button><button class="btn-icon" data-act="reveal" data-id="${esc(it.id)}" title="Show in Explorer">📁</button>`
      : (it.status === "downloading" || it.status === "connecting" || it.status === "queued"
        ? `<button class="btn-icon" data-act="pause" data-id="${esc(it.id)}" title="Pause">❚❚</button>`
        : `<button class="btn-icon" data-act="resume" data-id="${esc(it.id)}" title="Resume">▶</button><button class="btn-icon" data-act="refresh" data-id="${esc(it.id)}" title="Refresh Link">↻</button>`);
    return `<div class="dl-card ${sel}" data-select="${esc(it.id)}">
      <div class="dl-top">
        <div class="cat-box">${catGlyph(it.category)}</div>
        <div class="dl-title-wrap"><span class="dl-name">${esc(it.filename)}</span>${aiBadge}</div>
        <span class="pill pill-teal">⚡ ${segs}x</span>
        ${statusPill(it.status)}
        <div class="dl-actions">${actions}<button class="btn-icon" data-act="remove" data-id="${esc(it.id)}" title="Remove">✕</button></div>
      </div>
      <div class="progress-track"><div class="progress-fill ${it.status === "completed" ? "done" : ""}" style="width:${pct}%"></div></div>
      <div class="dl-meta">
        <span>${fmtBytes(it.downloaded_bytes)}${total ? ` / ${fmtBytes(total)} (${pct}%)` : ""}${host ? ` • ${esc(host)}` : ""}</span>
        <span class="dl-speed">${esc(rightTxt)}</span>
      </div>
    </div>`;
  }

  function renderList() {
    const el = document.getElementById("download-list");
    const items = filteredItems();
    if (!items.length) {
      el.innerHTML = `<div class="empty-state"><div><img src="icon.png" alt="" /><h3>${esc(t("emptyTitle"))}</h3><p>${esc(t("emptySub"))}</p></div></div>`;
      return;
    }
    const groups = new Map();
    const singles = [];
    for (const it of items) {
      const gk = groupKey(it.filename);
      if (gk) {
        if (!groups.has(gk)) groups.set(gk, []);
        groups.get(gk).push(it);
      } else {
        singles.push({ type: "single", it });
      }
    }
    const blocks = [];
    for (const [gk, list] of groups.entries()) {
      if (list.length < 2) {
        singles.push({ type: "single", it: list[0] });
        continue;
      }
      list.sort((a, b) => a.filename.localeCompare(b.filename));
      const done = list.filter((i) => i.status === "completed").length;
      const totBytes = list.reduce((a, b) => a + (b.total_bytes || b.downloaded_bytes || 0), 0);
      const dlBytes = list.reduce((a, b) => a + (b.downloaded_bytes || 0), 0);
      const exp = state.expandedGroups.has(gk);
      const first = list[0];
      blocks.push(`<div class="dl-card group-card" data-group="${esc(gk)}">
        <div class="dl-top">
          <div class="cat-box">◫</div>
          <div class="dl-title-wrap"><span class="dl-name">${esc(gk)}</span><span class="pill pill-green">${done}/${list.length} parts</span></div>
          ${done === list.length ? `<button class="btn-primary btn-sm" data-act="extract" data-id="${esc(first.id)}">${esc(t("extractPart1"))}</button>` : ""}
          <button class="btn-icon">${exp ? "▾" : "▸"}</button>
        </div>
        <div class="progress-track"><div class="progress-fill ${done === list.length ? "done" : ""}" style="width:${totBytes ? Math.round((dlBytes/totBytes)*100) : 0}%"></div></div>
        <div class="dl-meta"><span>${fmtBytes(dlBytes)} / ${fmtBytes(totBytes)}</span><span>${done === list.length ? "✓ Ready" : "Grouped split archive"}</span></div>
        ${exp ? `<div class="group-children">${list.map(renderRow).join("")}</div>` : ""}
      </div>`);
    }
    el.innerHTML = blocks.join("") + singles.map((x) => renderRow(x.it)).join("");
  }

  function renderInspector() {
    const el = document.getElementById("inspector");
    const it = (state.snapshot.items || []).find((i) => i.id === state.selectedId);
    if (!it) {
      el.innerHTML = `<div class="empty-state"><p>${esc(t("selectHint"))}</p></div>`;
      return;
    }
    const segs = (it.segments || []).slice(0, 16);
    const segHTML = segs.map((s) => {
      const len = Math.max(1, s.end - s.start + 1);
      const p = s.completed ? 100 : Math.min(100, Math.round((s.downloaded / len) * 100));
      return `<div class="seg-cell"><div class="seg-bar ${s.completed ? "done" : ""}"><div style="width:${p}%"></div></div><span>#${s.index + 1} ${p}%</span></div>`;
    }).join("");
    const isArchive = /\.(zip|rar|7z|tar|tar\.gz|tgz|001)$/i.test(it.filename);
    el.innerHTML = `
      <div class="insp-card">
        <div class="dl-top">
          <div class="cat-box">${catGlyph(it.category)}</div>
          <div style="min-width:0;flex:1"><div class="dl-name">${esc(it.filename)}</div><div class="muted">${esc(it.category)} • ${it.accepts_ranges ? "HTTP Range" : "Single stream"}</div></div>
        </div>
        ${it.source_label === "AI" ? `<span class="pill pill-ai" style="align-self:flex-start">✦ Via AI MCP</span>` : ""}
        ${it.error_message ? `<div class="scan-note">${esc(it.error_message)}</div>` : ""}
        <div class="insp-btns">
          ${it.status === "completed" ? `<button class="btn-secondary btn-sm" data-act="open" data-id="${esc(it.id)}">Open</button><button class="btn-secondary btn-sm" data-act="reveal" data-id="${esc(it.id)}">Explorer</button>` : ""}
          <button class="btn-secondary btn-sm" data-act="refresh" data-id="${esc(it.id)}">Refresh Link</button>
          ${it.status === "completed" ? `<button class="btn-secondary btn-sm" data-act="verify" data-id="${esc(it.id)}">${esc(t("verifyBtn"))}</button>` : ""}
        </div>
      </div>
      ${segs.length ? `<div class="insp-card"><h3>⚡ Parallel Segments (Work-Stealing)</h3><div class="seg-grid">${segHTML}</div></div>` : ""}
      <div class="insp-card">
        <div class="insp-kv"><span>Source URL</span><code dir="ltr">${esc(it.url)}</code></div>
        <div class="insp-kv"><span>Save Path</span><code dir="ltr">${esc(it.save_path)}</code></div>
        ${it.sha256 ? `<div class="insp-kv"><span>SHA-256</span><code dir="ltr">${esc(it.sha256)}</code></div>` : ""}
      </div>
      ${isArchive && it.status === "completed" ? `<div class="insp-card">
        <h3>Archive Extraction (Rust + 7-Zip/unar)</h3>
        <input id="insp-pw" type="text" placeholder="Optional password..." dir="ltr" />
        <button class="btn-primary btn-sm" data-act="extract" data-id="${esc(it.id)}">${esc(t("extractBtn"))}</button>
        ${it.extracted_path ? `<div class="insp-kv"><span>Extracted To</span><code dir="ltr">${esc(it.extracted_path)}</code></div>` : ""}
      </div>` : ""}
    `;
  }

  function renderAll() {
    renderCounts();
    renderList();
    renderInspector();
  }

  async function poll() {
    try {
      const snap = await invoke("get_snapshot");
      state.snapshot = snap;
      state.speedHistory.push(snap.global_speed_bps || 0);
      if (state.speedHistory.length > 32) state.speedHistory.shift();
      renderAll();
    } catch (e) {
      // Quietly ignore transient startup poll
    }
  }

  async function handleAction(act, id) {
    try {
      if (act === "pause") await invoke("pause_download", { id });
      else if (act === "resume") await invoke("resume_download", { id });
      else if (act === "remove") {
        await invoke("remove_download", { id, deleteFile: false });
        if (state.selectedId === id) state.selectedId = null;
      } else if (act === "open") {
        const it = state.snapshot.items.find((x) => x.id === id);
        if (it) await invoke("open_file", { path: it.save_path });
      } else if (act === "reveal") {
        const it = state.snapshot.items.find((x) => x.id === id);
        if (it) await invoke("reveal_in_folder", { path: it.save_path });
      } else if (act === "refresh") {
        state.refreshTargetId = id;
        document.getElementById("refresh-url-input").value = "";
        openModal("modal-refresh");
        return;
      } else if (act === "verify") {
        const hash = await invoke("verify_sha256", { id });
        toast("SHA-256: " + hash.slice(0, 16) + "…");
      } else if (act === "extract") {
        const pw = document.getElementById("insp-pw")?.value?.trim() || null;
        const res = await invoke("extract_archive", { request: { id, password: pw } });
        toast(res.success ? `Extracted ${res.files_count} files` : (res.message || "Extraction failed"));
      }
      await poll();
    } catch (err) {
      toast(String(err));
    }
  }

  // Scanner
  function applyTemplate(tpl, name, index) {
    if (!tpl.trim()) return name;
    const dot = name.lastIndexOf(".");
    const base = dot > 0 ? name.slice(0, dot) : name;
    const ext = dot > 0 ? name.slice(dot + 1) : "";
    return tpl
      .replace(/\{index:0(\d+)\}/g, (_, w) => String(index).padStart(Number(w), "0"))
      .replace(/\{index\}/g, String(index))
      .replace(/\{name\}/g, base)
      .replace(/\{ext\}/g, ext);
  }

  function renderScanResults() {
    const res = state.scanResult;
    const chipsEl = document.getElementById("scan-chips");
    const listEl = document.getElementById("scan-results");
    const warnEl = document.getElementById("scan-warning");
    if (!res) {
      chipsEl.innerHTML = "";
      listEl.innerHTML = "";
      warnEl.classList.add("hidden");
      document.getElementById("scan-summary").textContent = "";
      return;
    }
    const notes = [];
    if (res.requires_browser) notes.push(`Interactive page detected (${res.gate_reason || "JS/PoW"}). Open WebView2 Browser to view it directly.`);
    if (res.detected_passwords?.length) notes.push(`Password hint(s): ${res.detected_passwords.join(", ")}`);
    if (notes.length) { warnEl.textContent = notes.join(" • "); warnEl.classList.remove("hidden"); }
    else warnEl.classList.add("hidden");

    const extCounts = new Map();
    for (const l of res.links) {
      const e = (l.extension || "other").toLowerCase();
      extCounts.set(e, (extCounts.get(e) || 0) + 1);
    }
    chipsEl.innerHTML = [...extCounts.entries()].map(([ext, cnt]) => {
      const on = state.enabledExts.has(ext);
      return `<button class="chip ${on ? "on" : ""}" data-ext="${esc(ext)}">${on ? "✓" : "○"} .${esc(ext.toUpperCase())} (${cnt})</button>`;
    }).join("");

    const tpl = document.getElementById("scan-rename").value;
    const visible = res.links.filter((l) => state.enabledExts.has((l.extension || "other").toLowerCase()));
    listEl.innerHTML = visible.map((l, idx) => {
      const chk = state.selectedUrls.has(l.url) ? "checked" : "";
      const preview = applyTemplate(tpl, l.filename, idx + 1);
      return `<label class="scan-item"><input type="checkbox" data-url="${esc(l.url)}" ${chk} /><span class="scan-item-name" dir="ltr">${esc(preview)}</span><span class="muted">${l.size_bytes ? fmtBytes(l.size_bytes) : esc(l.extension || "")}</span></label>`;
    }).join("");
    document.getElementById("scan-summary").textContent = `${state.selectedUrls.size} selected / ${res.links.length} found (${res.pages_scanned || 1} page(s))`;
  }

  async function runScan() {
    const raw = document.getElementById("scan-url").value.trim();
    if (!raw) return;
    const isHtml = raw.startsWith("<");
    const url = isHtml ? "https://example.local/" : raw;
    toast("Scanning...");
    try {
      const res = await invoke("scan_page", {
        url,
        options: {
          include_images: document.getElementById("scan-images").checked,
          include_page_assets: document.getElementById("scan-assets").checked,
          deduplicate: true,
          raw_html: isHtml ? raw : null,
          max_pages: Math.max(1, Math.min(10, Number(document.getElementById("scan-pages").value) || 1))
        }
      });
      state.scanResult = res;
      state.enabledExts = new Set(res.links.map((l) => (l.extension || "other").toLowerCase()));
      state.selectedUrls = new Set(res.links.map((l) => l.url));
      renderScanResults();
    } catch (e) {
      toast(String(e));
    }
  }

  async function enqueueScanned() {
    if (!state.scanResult) return;
    const tpl = document.getElementById("scan-rename").value;
    const hints = state.scanResult.detected_passwords || [];
    const chosen = state.scanResult.links.filter((l) => state.selectedUrls.has(l.url));
    if (!chosen.length) { toast("No links selected"); return; }
    const items = chosen.map((l, idx) => ({
      url: l.url,
      filename: applyTemplate(tpl, l.filename, idx + 1),
      source_page: state.scanResult.source_url,
      category: l.category,
      expected_size: l.size_bytes,
      content_type: l.content_type,
      password_hints: hints,
      referer: state.scanResult.source_url
    }));
    try {
      await invoke("enqueue_downloads", { request: { items, start_paused: false } });
      closeModal("modal-scan");
      toast(`Queued ${items.length} download(s)`);
      await poll();
    } catch (e) {
      toast(String(e));
    }
  }

  // AI Harness Connect Wizard
  async function loadHarnesses() {
    const listEl = document.getElementById("harness-list");
    try {
      const list = await invoke("list_ai_harnesses");
      listEl.innerHTML = list.map((h) => `
        <div class="harness-row ${h.connected ? "on" : ""}">
          <div class="cat-box" style="${h.connected ? "background:var(--green-soft);color:var(--green-text)" : ""}">${h.is_toml ? "&lt;/&gt;" : "✦"}</div>
          <div class="harness-info">
            <div class="harness-name">${esc(h.display_name)}${h.connected ? `<span class="pill pill-green">${esc(t("connectedBadge"))}</span>` : ""}</div>
            <div class="harness-path" dir="ltr">${esc(h.display_path)}</div>
          </div>
          <button class="${h.connected ? "btn-secondary" : "btn-primary"} btn-sm" data-harness="${esc(h.id)}" data-connected="${h.connected ? "1" : "0"}">${esc(h.connected ? t("disconnectBtn") : t("connectBtn"))}</button>
        </div>
      `).join("");
    } catch (e) {
      listEl.innerHTML = `<div class="muted">${esc(String(e))}</div>`;
    }
  }

  async function openSettings() {
    try {
      const cfg = await invoke("get_config");
      document.getElementById("cfg-dir").value = cfg.default_download_dir || "";
      document.getElementById("cfg-concurrent").value = cfg.max_concurrent_downloads || 4;
      document.getElementById("cfg-segments").value = cfg.segments_per_download || 8;
      document.getElementById("cfg-speed").value = Math.round((cfg.speed_limit_bps || 0) / 1024);
      document.getElementById("cfg-proxy").value = cfg.proxy_url || "";
      document.getElementById("cfg-categorize").checked = !!cfg.auto_categorize_folders;
      document.getElementById("cfg-autoextract").checked = !!cfg.auto_extract_archives;
      document.getElementById("cfg-checksum").checked = !!cfg.verify_checksum_on_complete;
      document.getElementById("cfg-bridge").checked = !!cfg.ai_bridge_enabled;
      document.getElementById("cfg-passwords").value = (cfg.saved_passwords || []).join("\n");
      document.getElementById("pref-lang").value = state.lang;
      document.getElementById("pref-theme").value = state.theme;
      state.bridgeInfo = await invoke("get_mcp_bridge_info");
      document.getElementById("mcp-snippet-path").textContent = `${state.bridgeInfo.mcp_binary_path}  (127.0.0.1:${state.bridgeInfo.port})`;
    } catch (e) {
      toast(String(e));
    }
    openModal("modal-settings");
  }

  async function saveSettings() {
    try {
      const cur = await invoke("get_config");
      const next = {
        ...cur,
        default_download_dir: document.getElementById("cfg-dir").value.trim(),
        max_concurrent_downloads: Number(document.getElementById("cfg-concurrent").value) || 4,
        segments_per_download: Number(document.getElementById("cfg-segments").value) || 8,
        speed_limit_bps: Math.max(0, Number(document.getElementById("cfg-speed").value) || 0) * 1024,
        proxy_url: document.getElementById("cfg-proxy").value.trim() || null,
        auto_categorize_folders: document.getElementById("cfg-categorize").checked,
        auto_extract_archives: document.getElementById("cfg-autoextract").checked,
        verify_checksum_on_complete: document.getElementById("cfg-checksum").checked,
        ai_bridge_enabled: document.getElementById("cfg-bridge").checked,
        saved_passwords: document.getElementById("cfg-passwords").value.split(/\r?\n/).map((s) => s.trim()).filter(Boolean)
      };
      await invoke("update_config", { config: next });
      state.lang = document.getElementById("pref-lang").value;
      state.theme = document.getElementById("pref-theme").value;
      localStorage.setItem("lh_lang", state.lang);
      localStorage.setItem("lh_theme", state.theme);
      applyPrefs();
      closeModal("modal-settings");
      toast("Settings saved");
      await poll();
    } catch (e) {
      toast(String(e));
    }
  }

  // Event bindings
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".nav-item").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      state.filter = btn.dataset.filter;
      document.getElementById("view-title").textContent = btn.querySelector(".nav-text").textContent;
      renderList();
    });
  });
  document.getElementById("search-input").addEventListener("input", (e) => { state.search = e.target.value; renderList(); });
  document.getElementById("btn-open-scan").addEventListener("click", () => openModal("modal-scan"));
  document.getElementById("btn-run-scan").addEventListener("click", runScan);
  document.getElementById("scan-rename").addEventListener("input", renderScanResults);
  document.getElementById("btn-enqueue-selected").addEventListener("click", enqueueScanned);
  document.getElementById("btn-open-browser").addEventListener("click", async () => {
    const u = document.getElementById("scan-url").value.trim() || "https://example.com";
    try { await invoke("open_browser_window", { url: u }); } catch (e) { toast(String(e)); }
  });
  document.getElementById("btn-select-all").addEventListener("click", () => {
    if (!state.scanResult) return;
    state.scanResult.links.forEach((l) => { if (state.enabledExts.has((l.extension || "other").toLowerCase())) state.selectedUrls.add(l.url); });
    renderScanResults();
  });
  document.getElementById("btn-select-none").addEventListener("click", () => { state.selectedUrls.clear(); renderScanResults(); });
  document.getElementById("scan-chips").addEventListener("click", (e) => {
    const btn = e.target.closest("[data-ext]");
    if (!btn) return;
    const ext = btn.dataset.ext;
    if (state.enabledExts.has(ext)) {
      state.enabledExts.delete(ext);
      state.scanResult.links.forEach((l) => { if ((l.extension || "other").toLowerCase() === ext) state.selectedUrls.delete(l.url); });
    } else {
      state.enabledExts.add(ext);
      state.scanResult.links.forEach((l) => { if ((l.extension || "other").toLowerCase() === ext) state.selectedUrls.add(l.url); });
    }
    renderScanResults();
  });
  document.getElementById("scan-results").addEventListener("change", (e) => {
    const u = e.target.dataset.url;
    if (!u) return;
    if (e.target.checked) state.selectedUrls.add(u); else state.selectedUrls.delete(u);
    document.getElementById("scan-summary").textContent = `${state.selectedUrls.size} selected / ${state.scanResult.links.length} found`;
  });

  document.getElementById("download-list").addEventListener("click", (e) => {
    const actBtn = e.target.closest("[data-act]");
    if (actBtn) { e.stopPropagation(); handleAction(actBtn.dataset.act, actBtn.dataset.id); return; }
    const grp = e.target.closest("[data-group]");
    const card = e.target.closest("[data-select]");
    if (card) { state.selectedId = card.dataset.select; renderList(); renderInspector(); return; }
    if (grp) {
      const k = grp.dataset.group;
      if (state.expandedGroups.has(k)) state.expandedGroups.delete(k); else state.expandedGroups.add(k);
      renderList();
    }
  });
  document.getElementById("inspector").addEventListener("click", (e) => {
    const actBtn = e.target.closest("[data-act]");
    if (actBtn) handleAction(actBtn.dataset.act, actBtn.dataset.id);
  });

  document.getElementById("btn-pause-all").addEventListener("click", async () => { await invoke("pause_all"); await poll(); });
  document.getElementById("btn-resume-all").addEventListener("click", async () => { await invoke("resume_all"); await poll(); });
  document.getElementById("btn-clear-done").addEventListener("click", async () => { await invoke("clear_completed"); await poll(); });
  document.getElementById("btn-toggle-insp").addEventListener("click", () => {
    state.showInspector = !state.showInspector;
    document.getElementById("app").classList.toggle("no-inspector", !state.showInspector);
  });

  document.getElementById("btn-ai-wizard").addEventListener("click", async () => { await loadHarnesses(); openModal("modal-ai"); });
  document.getElementById("btn-open-wizard-from-settings").addEventListener("click", async () => { closeModal("modal-settings"); await loadHarnesses(); openModal("modal-ai"); });
  document.getElementById("btn-ai-skip").addEventListener("click", () => { localStorage.setItem("lh_ai_onboarding_shown", "1"); closeModal("modal-ai"); });
  document.getElementById("btn-ai-done").addEventListener("click", () => { localStorage.setItem("lh_ai_onboarding_shown", "1"); closeModal("modal-ai"); });
  document.getElementById("harness-list").addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-harness]");
    if (!btn) return;
    const id = btn.dataset.harness;
    const isConnected = btn.dataset.connected === "1";
    try {
      await invoke(isConnected ? "disconnect_ai_harness" : "connect_ai_harness", { id });
      toast(isConnected ? "Disconnected" : "Connected ✓");
      await loadHarnesses();
    } catch (err) {
      toast(String(err));
    }
  });

  document.getElementById("btn-settings").addEventListener("click", openSettings);
  document.getElementById("btn-save-settings").addEventListener("click", saveSettings);
  document.getElementById("btn-pick-dir").addEventListener("click", async () => {
    const picked = await invoke("pick_folder");
    if (picked) document.getElementById("cfg-dir").value = picked;
  });
  document.getElementById("accent-row").addEventListener("click", (e) => {
    const b = e.target.closest("[data-accent-pick]");
    if (!b) return;
    state.accent = b.dataset.accentPick;
    localStorage.setItem("lh_accent", state.accent);
    applyPrefs();
  });
  document.getElementById("btn-copy-json").addEventListener("click", async () => {
    if (state.bridgeInfo?.json_snippet) { await navigator.clipboard.writeText(state.bridgeInfo.json_snippet); toast("JSON copied"); }
  });
  document.getElementById("btn-copy-toml").addEventListener("click", async () => {
    if (state.bridgeInfo?.toml_snippet) { await navigator.clipboard.writeText(state.bridgeInfo.toml_snippet); toast("TOML copied"); }
  });

  document.getElementById("btn-confirm-refresh").addEventListener("click", async () => {
    const newUrl = document.getElementById("refresh-url-input").value.trim();
    if (!newUrl || !state.refreshTargetId) return;
    try {
      await invoke("refresh_download_url", { id: state.refreshTargetId, newUrl, cookies: null });
      closeModal("modal-refresh");
      toast("Link refreshed & resuming");
      await poll();
    } catch (e) { toast(String(e)); }
  });

  document.getElementById("btn-donate").addEventListener("click", () => openModal("modal-donate"));
  document.getElementById("btn-open-github").addEventListener("click", () => invoke("open_url", { url: "https://github.com/Mehrdadgame/Downloader" }));
  document.querySelectorAll("[data-copy]").forEach((btn) => {
    btn.addEventListener("click", async () => { await navigator.clipboard.writeText(btn.dataset.copy); toast("Address copied"); });
  });
  document.querySelectorAll("[data-close]").forEach((btn) => {
    btn.addEventListener("click", () => closeModal(btn.dataset.close));
  });

  // Smart Sources modal (Hugging Face, Torrent/Magnet, Video/Audio)
  let hfData = null, hfSel = new Set(), mediaData = null;
  document.getElementById("btn-open-tools").addEventListener("click", async () => {
    openModal("modal-tools");
    try {
      const st = await invoke("get_tool_status");
      document.getElementById("aria2-note").classList.toggle("hidden", !!st.aria2c);
      document.getElementById("ytdlp-note").classList.toggle("hidden", !!st.ytdlp);
    } catch {}
  });
  document.getElementById("tools-tabs").addEventListener("click", (e) => {
    const b = e.target.closest("[data-tool-tab]");
    if (!b) return;
    const tname = b.dataset.toolTab;
    document.querySelectorAll("#tools-tabs .chip").forEach((c) => c.classList.toggle("on", c === b));
    document.getElementById("pane-hf").classList.toggle("hidden", tname !== "hf");
    document.getElementById("pane-torrent").classList.toggle("hidden", tname !== "torrent");
    document.getElementById("pane-media").classList.toggle("hidden", tname !== "media");
  });
  document.getElementById("btn-hf-fetch").addEventListener("click", async () => {
    const repo = document.getElementById("hf-repo").value.trim();
    if (!repo) return;
    const mirror = document.getElementById("hf-mirror").value.trim() || null;
    const token = document.getElementById("hf-token").value.trim() || null;
    try {
      hfData = await invoke("hf_list_files", { repo, mirror, token });
      hfSel = new Set(hfData.files.filter((f) => f.is_gguf).slice(0, 1).map((f) => f.path));
      document.getElementById("hf-results").innerHTML = hfData.files.map((f) => `
        <label class="scan-item">
          <input type="checkbox" data-hf="${esc(f.path)}" ${hfSel.has(f.path) ? "checked" : ""} />
          <span class="scan-item-name" dir="ltr">${esc(f.filename)} ${f.quant_label ? `<span class="pill pill-teal">${esc(f.quant_label)}</span>` : ""} ${f.sha256 ? `<span class="pill pill-green">SHA-256</span>` : ""}</span>
          <span class="muted">${fmtBytes(f.size_bytes)}</span>
        </label>`).join("");
      document.getElementById("hf-summary").textContent = `${hfData.repo_id} — ${hfData.files.length} files`;
    } catch (e) { toast(String(e)); }
  });
  document.getElementById("hf-results").addEventListener("change", (e) => {
    const p = e.target.dataset.hf;
    if (!p) return;
    if (e.target.checked) hfSel.add(p); else hfSel.delete(p);
  });
  document.getElementById("btn-hf-dl").addEventListener("click", async () => {
    if (!hfData || !hfSel.size) return;
    const token = document.getElementById("hf-token").value.trim();
    const chosen = hfData.files.filter((f) => hfSel.has(f.path));
    const items = chosen.map((f) => ({
      url: f.download_url, filename: f.filename, source_page: `${hfData.host}/${hfData.repo_id}`,
      category: "code", expected_size: f.size_bytes || null, password_hints: [],
      expected_sha256: f.sha256 || null, source_label: "AI",
      custom_headers: token ? { Authorization: `Bearer ${token}` } : null
    }));
    try {
      await invoke("enqueue_downloads", { request: { items, start_paused: false, auto_categorize: false } });
      closeModal("modal-tools"); toast(`Queued ${items.length} model file(s)`); await poll();
    } catch (e) { toast(String(e)); }
  });
  document.getElementById("btn-tor-pick").addEventListener("click", async () => {
    const p = await invoke("pick_torrent_file");
    if (p) { document.getElementById("tor-input").value = p; document.getElementById("btn-tor-inspect").click(); }
  });
  document.getElementById("btn-tor-inspect").addEventListener("click", async () => {
    const source = document.getElementById("tor-input").value.trim();
    if (!source) return;
    try {
      const m = await invoke("parse_torrent", { source });
      document.getElementById("tor-summary").textContent = `${m.name} • ${fmtBytes(m.total_bytes)} • ${m.trackers.length} tracker(s)`;
      document.getElementById("tor-results").innerHTML = (m.files || []).map((f) => `<div class="scan-item"><span class="scan-item-name" dir="ltr">${esc(f.path)}</span><span class="muted">${fmtBytes(f.size_bytes)}</span></div>`).join("") || `<div class="muted" style="padding:8px">Info-Hash: ${esc(m.info_hash || "—")}</div>`;
      document.getElementById("btn-tor-start").disabled = !m.aria2c_available;
    } catch (e) { toast(String(e)); }
  });
  document.getElementById("btn-tor-start").addEventListener("click", async () => {
    const source = document.getElementById("tor-input").value.trim();
    if (!source) return;
    try { await invoke("enqueue_torrent", { source, destinationDir: null }); closeModal("modal-tools"); toast("Torrent queued"); await poll(); }
    catch (e) { toast(String(e)); }
  });
  document.getElementById("btn-media-probe").addEventListener("click", async () => {
    const url = document.getElementById("media-url").value.trim();
    if (!url) return;
    try {
      mediaData = await invoke("probe_media", { url });
      document.getElementById("media-title").textContent = mediaData.title;
      const opts = [`<option value="">Best available</option>`].concat(
        mediaData.formats.filter((f) => f.has_video).slice(-12).reverse().map((f) => `<option value="${esc(f.format_id)}">${esc(f.resolution)} (${esc(f.ext)})</option>`)
      );
      document.getElementById("media-format").innerHTML = opts.join("");
    } catch (e) { toast(String(e)); }
  });
  document.getElementById("btn-media-dl").addEventListener("click", async () => {
    const url = (mediaData?.url || document.getElementById("media-url").value.trim());
    if (!url) return;
    const audioOnly = document.getElementById("media-audio").checked;
    const formatId = audioOnly ? null : (document.getElementById("media-format").value || null);
    try {
      await invoke("enqueue_media", { url, title: mediaData?.title || null, formatId, audioOnly, destinationDir: null });
      closeModal("modal-tools"); toast("Media download queued"); await poll();
    } catch (e) { toast(String(e)); }
  });

  applyPrefs();
  poll();
  setInterval(poll, 700);

  if (!localStorage.getItem("lh_ai_onboarding_shown")) {
    setTimeout(async () => { await loadHarnesses(); openModal("modal-ai"); }, 600);
  }
})();
