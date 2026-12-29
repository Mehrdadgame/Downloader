(() => {
  const html = document.documentElement;
  let lang = "en";
  let theme = localStorage.getItem("lh_site_theme") || "dark";
  html.dataset.theme = theme;

  function applyLang() {
    html.lang = lang;
    html.dir = lang === "fa" ? "rtl" : "ltr";
    document.getElementById("btn-lang").textContent = lang === "fa" ? "EN" : "FA";
    document.querySelectorAll("[data-en]").forEach((el) => {
      el.textContent = el.getAttribute("data-" + lang) || el.getAttribute("data-en");
    });
  }
  document.getElementById("btn-lang").addEventListener("click", () => {
    lang = lang === "en" ? "fa" : "en";
    applyLang();
  });
  document.getElementById("btn-theme").addEventListener("click", () => {
    theme = theme === "dark" ? "light" : "dark";
    html.dataset.theme = theme;
    localStorage.setItem("lh_site_theme", theme);
    document.getElementById("btn-theme").textContent = theme === "dark" ? "☀" : "☾";
  });

  document.getElementById("showcase-tabs").addEventListener("click", (e) => {
    const b = e.target.closest("[data-img]");
    if (!b) return;
    document.querySelectorAll("#showcase-tabs .tab").forEach((t) => t.classList.remove("active"));
    b.classList.add("active");
    document.getElementById("showcase-img").src = b.dataset.img;
  });

  function toast(msg) {
    const t = document.getElementById("toast");
    t.textContent = msg;
    t.classList.remove("hidden");
    setTimeout(() => t.classList.add("hidden"), 2000);
  }
  document.getElementById("btn-copy-mcp").addEventListener("click", async () => {
    await navigator.clipboard.writeText(document.getElementById("mcp-code").textContent);
    toast(lang === "fa" ? "کپی شد!" : "Copied!");
  });
  document.querySelectorAll("[data-copy]").forEach((b) => {
    b.addEventListener("click", async () => {
      await navigator.clipboard.writeText(b.dataset.copy);
      toast(lang === "fa" ? "آدرس کپی شد!" : "Address copied!");
    });
  });

  document.getElementById("btn-theme").textContent = theme === "dark" ? "☀" : "☾";
  applyLang();

  // Live GitHub star count + latest release links
  fetch("https://api.github.com/repos/Mehrdadgame/Downloader")
    .then((r) => r.ok ? r.json() : null)
    .then((d) => {
      if (d && typeof d.stargazers_count === "number") {
        document.getElementById("star-count").textContent = String(d.stargazers_count);
      }
    }).catch(() => {});

  fetch("https://api.github.com/repos/Mehrdadgame/Downloader/releases/latest")
    .then((r) => r.ok ? r.json() : null)
    .then((rel) => {
      if (!rel || !rel.tag_name) return;
      document.getElementById("nav-ver").textContent = rel.tag_name;
      const assets = rel.assets || [];
      const dmg = assets.find((a) => a.name.endsWith(".dmg"));
      const exe = assets.find((a) => a.name.endsWith(".exe"));
      if (dmg) document.getElementById("dl-mac").href = dmg.browser_download_url;
      if (exe) document.getElementById("dl-win").href = exe.browser_download_url;
    }).catch(() => {});
})();
