// Run with node --test tests/streams.mjs. No browser, native host or network.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

function frame() {
  const page = {
    URL, location: new URL("https://player.test/watch?v=1"),
    chrome: { runtime: { onMessage: { addListener() {} } } },
    document: { querySelectorAll: () => [{}] },
  };
  vm.runInNewContext(readFileSync(new URL("../extension/common/streams.js", import.meta.url), "utf8"), page);
  return { ...page.__turbodmStreams, page };
}

test("blob player selects the master and keeps its signature", () => {
  const { observe, find, page } = frame();
  const master = "https://cdn.test/v/master.m3u8?sig=example";
  observe(master);
  observe("https://cdn.test/v/720/index.m3u8");
  observe("https://cdn.test/v/720/file1.ts");
  assert.equal(find({ currentSrc: "blob:https://player.test/id" }), master);
  assert.equal(find({ currentSrc: "https://cdn.test/file.mp4" }), null);
  page.location.search = "?v=2";
  assert.equal(find({}), null);
});

test("extensionless playlist, DASH and more than one video", () => {
  const { observe, find, page } = frame();
  const url = "https://cdn.test/player?id=42";
  observe(url, true);
  assert.equal(find({}), url);
  page.document.querySelectorAll = () => [{}, {}];
  assert.equal(find({}), null);
  assert.equal(find({ src: "https://cdn.test/other.MPD?a=3" }), "https://cdn.test/other.MPD?a=3");
  assert.equal(find({ src: "https://cdn.test/a.M3U8" }), "https://cdn.test/a.M3U8");
});

test("partial clips require consecutive parts, deduplicate retries and reject mixed streams", () => {
  const { observe, partial } = frame();
  const u = n => "https://cdn.test/seg" + n + ".ts?test=1";
  observe(u(3));
  observe(u(1));
  assert.equal(partial(), null);
  observe(u(2));
  observe(u(2));
  assert.deepEqual([...partial()], [u(1), u(2), u(3)]);
  observe("https://cdn.test/other4.ts");
  assert.equal(partial(), null);
});

test("frames do not share requests or treat a YouTube media URL as a playlist", () => {
  const f = frame();
  f.observe("https://cdn.test/stream.m3u8");
  const other = frame();
  other.observe("https://cdn.googlevideo.com/videoplayback.m3u8");
  assert.equal(other.find({}), null);
  f.page.location = new URL("https://www.youtube.com/watch?v=1");
  f.observe("https://cdn.test/stream.m3u8");
  assert.equal(f.find({}), null);
});
