"""Loopback smoke test. Pass a built TurboDM executable and put yt-dlp, ffmpeg and ffprobe on PATH."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Player(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def guess_type(self, path):
        if Path(path).name == "movie":
            return "application/vnd.apple.mpegurl"
        return super().guess_type(path)

    def do_GET(self):
        if self.path == "/part2.ts" and not self.server.dropped:
            self.server.dropped = True
            return self.send_error(503)
        if self.path == "/stall.bin":
            self.send_response(200)
            self.send_header("Content-Length", str(8 * 32768))
            self.end_headers()
            for i in range(8):
                if i == 4:
                    time.sleep(5)
                self.wfile.write(bytes([i]) * 32768)
                self.wfile.flush()
                time.sleep(0.35)
            return
        super().do_GET()


def exercise(exe, home):
    tools = home / "data" / "tools"
    tools.mkdir(parents=True)
    if os.name == "nt":
        shutil.copy2(shutil.which("yt-dlp.exe"), tools / "yt-dlp.exe")
        (tools / "yt-dlp.checked").write_text(str(int(time.time())))
    (home / "config").mkdir()
    (home / "config" / "settings.json").write_text(json.dumps({
        "use_categories": False, "check_updates": False, "browsers_offered": True,
    }))
    public = home / "public"
    public.mkdir()
    subprocess.run([
        "ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=size=176x144:rate=10",
        "-t", "5", "-threads", "1", "-c:v", "libx264", "-g", "10", "-sc_threshold", "0", "-an",
        "-f", "hls", "-hls_time", "1", "-hls_playlist_type", "vod", "-hls_segment_filename",
        "part%d.ts", "stream.m3u8",
    ], cwd=public, check=True, timeout=30)
    for name in ("master.m3u8", "movie"):
        (public / name).write_bytes(b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=200000,RESOLUTION=176x144\nstream.m3u8\n")

    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Player, directory=str(public))) as server:
        server.dropped = False
        threading.Thread(target=server.serve_forever, daemon=True).start()

        def get(name, dest):
            dest.mkdir()
            url = f"http://127.0.0.1:{server.server_port}/{name}"
            result = subprocess.run([exe, "get", url, "-d", dest], env=dict(os.environ, TURBODM_HOME=str(home)),
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=105)
            text = result.stdout.decode("utf-8", errors="replace")
            assert result.returncode == 0, text[-1500:]
            return text

        try:
            for i, url in enumerate(("master.m3u8?test=1", "movie")):
                dest = home / str(i)
                get(url, dest)
                video, = dest.glob("*.mp4")
                duration = subprocess.check_output([
                    "ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", video,
                ], timeout=15)
                assert abs(float(duration) - 5) < 0.2, duration
                print(url, "passed")
            assert server.dropped
            dest = home / "stalled"
            assert "Waiting for data" in get("stall.bin", dest)
            assert (dest / "stall.bin").read_bytes() == b"".join(bytes([i]) * 32768 for i in range(8))
            print("Stall and recovery passed")
        finally:
            server.shutdown()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="turbodm-hls-") as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
