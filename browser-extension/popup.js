async function getActiveUrl() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  return tab && tab.url ? tab.url : "";
}

function dispatch(mode, url) {
  if (!/^https?:\/\//i.test(url)) {
    document.getElementById("status").textContent = "Open an http(s) page first.";
    return;
  }
  const dest = `linkharbor://${mode}?url=${encodeURIComponent(url)}`;
  chrome.tabs.create({ url: dest, active: false }, (t) => {
    document.getElementById("status").textContent = "Sent to LinkHarbor!";
    setTimeout(() => {
      if (t && t.id) chrome.tabs.remove(t.id).catch(() => {});
      window.close();
    }, 600);
  });
}

getActiveUrl().then((url) => {
  if (url) document.getElementById("status").textContent = url.slice(0, 60);
  document.getElementById("scan").addEventListener("click", () => dispatch("scan", url));
  document.getElementById("direct").addEventListener("click", () => dispatch("download", url));
});
