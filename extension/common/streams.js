// One frame, one document. Keep playback hints in memory only. Blob URLs belong to
// the player, so look for the playlist it fetched before it started requesting parts.
"use strict";
globalThis.__turbodmStreams ??= (() => {
  const api = globalThis.browser ?? globalThis.chrome;
  const playlists = new Map();
  const groups = new Map();
  let lastPart = null;
  let page = location.href;
  const manifest = /\.(m3u8|mpd)$/i;
  const segment = /\.(ts|m4s|cmfv|cmfa)$/i;
  const youtube = /(^|\.)(youtube\.com|youtu\.be|youtube-nocookie\.com|googlevideo\.com)$/i;

  function resetIfNavigated() {
    if (page === location.href) return;
    playlists.clear();
    groups.clear();
    lastPart = null;
    page = location.href;
  }

  function web(address) {
    try {
      const u = new URL(address);
      if (/^https?:$/.test(u.protocol) && !u.username && !u.password && !youtube.test(u.hostname)) return u;
    } catch { /* not an address */ }
    return null;
  }

  function observe(address, byType = false) {
    if (!byType && !/\.(m3u8|mpd|ts|m4s|cmfv|cmfa)([?#]|$)/i.test(address)) return;
    resetIfNavigated();
    const u = web(address);
    if (!u || address.length > 8192) return;
    if (byType || manifest.test(u.pathname)) {
      playlists.delete(address);
      playlists.set(address, u);
      if (playlists.size > 24) playlists.delete(playlists.keys().next().value);
    } else if (segment.test(u.pathname)) {
      lastPart = u;
      // An explicit fallback for a player with no visible playlist. Never invent
      // any URLs, fill holes, combine renditions, or present a partial clip as full.
      const m = /^(.*?)(\d{1,12})\.ts$/i.exec(u.pathname);
      if (!m) return;
      const key = u.origin + m[1];
      const parts = groups.get(key) || new Map();
      parts.set(Number(m[2]), address);
      if (parts.size > 512) parts.delete(parts.keys().next().value);
      groups.delete(key);
      groups.set(key, parts);
      if (groups.size > 4) groups.delete(groups.keys().next().value);
    }
  }

  function partial() {
    resetIfNavigated();
    const parts = [...groups.values()].at(-1);
    if (!parts || parts.size < 2) return null;
    const keys = [...parts.keys()].sort((a, b) => a - b);
    if (keys.at(-1) - keys[0] + 1 !== keys.length) return null;
    const urls = keys.map(k => parts.get(k));
    return JSON.stringify(urls).length <= 220000 ? urls : null;
  }

  function find(video) {
    resetIfNavigated();
    if (youtube.test(location.hostname)) return null;
    const src = web(video?.currentSrc || video?.src);
    if (src && (manifest.test(src.pathname) || playlists.has(src.href))) return src.href;
    if (src && !segment.test(src.pathname)) return null; // ordinary MP4, etc.
    for (const source of video?.querySelectorAll?.("source[src]") || []) {
      const u = web(source.src);
      if (u && (manifest.test(u.pathname) || /mpegurl|dash\+xml/i.test(source.type))) return u.href;
    }
    // Never use a different player's traffic in a feed.
    if (document.querySelectorAll("video").length > 1) return null;
    const part = src || lastPart;
    const recent = [...playlists.values()].reverse();
    const related = part && recent.filter(u => u.origin === part.origin &&
      part.pathname.startsWith(u.pathname.slice(0, u.pathname.lastIndexOf("/") + 1)));
    const candidates = related?.length ? related : recent;
    const master = candidates.find(u => /(?:^|\/)(?:master|multivariant)(?:[._-]|$)/i.test(u.pathname));
    return (master || candidates[0])?.href || null;
  }

  api.runtime.onMessage.addListener((message, _sender, reply) => {
    if (message?.type === "tdm-manifest") observe(message.url, true);
    if (message?.type === "tdm-find-stream") reply({ url: find(document.querySelector("video")), page: location.href });
    return false;
  });
  if (typeof PerformanceObserver === "function") {
    try {
      new PerformanceObserver(list => {
        for (const entry of list.getEntries()) observe(entry.name);
      }).observe({ type: "resource", buffered: true });
    } catch { /* webRequest and direct <source> are still available */ }
  }
  return { find, observe, partial };
})();
