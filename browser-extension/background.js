function openLinkHarbor(mode, targetUrl) {
  if (!targetUrl || !/^https?:\/\//i.test(targetUrl)) return;
  const dest = `linkharbor://${mode}?url=${encodeURIComponent(targetUrl)}`;
  chrome.tabs.create({ url: dest, active: false }, (tab) => {
    setTimeout(() => {
      if (tab && tab.id) chrome.tabs.remove(tab.id).catch(() => {});
    }, 800);
  });
}

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: "lh-scan-page",
    title: "Scan Page with LinkHarbor",
    contexts: ["page"]
  });
  chrome.contextMenus.create({
    id: "lh-download-link",
    title: "Download Link with LinkHarbor",
    contexts: ["link"]
  });
});

chrome.contextMenus.onClicked.addListener((info, tab) => {
  if (info.menuItemId === "lh-scan-page") {
    openLinkHarbor("scan", info.pageUrl || (tab && tab.url));
  } else if (info.menuItemId === "lh-download-link" && info.linkUrl) {
    openLinkHarbor("download", info.linkUrl);
  }
});
