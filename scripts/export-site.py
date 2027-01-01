"""Run python3 scripts/export-site.py target/export-test with the release server running.

Use a fresh output directory. Its vercel.json selects public/ as the static root.
"""

import hashlib
import json
import re
import sys
from html.parser import HTMLParser
from http.client import HTTPConnection
from pathlib import Path
from urllib.parse import urljoin, urlsplit

HOST = "127.0.0.1:7341"
SITE = "https://zkorchid.com"
RELEASE = "https://github.com/ZKOrchid/zkOrchid/releases/download/v0.3.1/"
ARCHIVES = (
    "zkorchid-windows-x64.zip", "zkorchid-linux-x64.tar.gz", "zkorchid-macos-arm64.tar.gz",
    "zkorchid-0.3.1.vsix", "zkorchid-sdk.zip", "zkorchid-source.zip",
)
REDIRECTS = {"/downloads/" + name: RELEASE + name for name in ARCHIVES}
PAGES = ("/", "/docs", "/playground", "/tools", "/packages", "/downloads", "/verification", "/mainnet")
ALIASES = {"/guide": "/docs", "/install": "/downloads"}
HTML = PAGES + tuple(ALIASES)
MANIFEST = "/downloads/SHA256SUMS"
ASSETS = {
    "text/plain": (
        "/llms", "/llms.txt", "/sdk", "/spec", "/security", "/packages/payments", "/mainnet.zko", "/mainnet.json.sig",
        "/packages/ranges", "/invoice.zko", "/threshold.zko", "/clamp.zko", "/basket.zko", "/split.zko",
    ),
    "text/javascript": ("/app.js", "/lab.js", "/qrcode.js", "/worker.js", "/hints.js", "/docs.js", "/verify.js", "/runtime/zkorchid.js"),
    "text/css": ("/style.css",),
    "application/json": ("/registry", "/threshold.json", "/basket.json", "/split.json", "/mainnet.json"),
    "application/wasm": ("/runtime/zkorchid_bg.wasm",),
    "application/octet-stream": (MANIFEST,),
    "image/svg+xml": tuple(f"/diagrams/{name}.svg" for name in (
        "01-disclosure", "02-proof-flow", "03-tamper-check", "04-basket", "05-invoice", "06-coverage",
    )),
    "image/jpeg": ("/zkorchid-share.jpg",),
    "image/png": ("/orchid.png",),
    "image/webp": tuple(f"/flowers/{name}.webp" for name in ("silk", "blush", "nocturne", "porcelain", "canopy", "unfurl", "sprig")),
}
TYPES = {path: mime for mime, paths in ASSETS.items() for path in paths}
ROUTES = set(HTML) | TYPES.keys() | REDIRECTS.keys()
SECURITY = {
    "Cache-Control": "no-store",
    "Content-Security-Policy": "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; "
                              "worker-src 'self'; frame-ancestors 'none'; base-uri 'none'; "
                              "form-action 'none'; object-src 'none'",
    "X-Content-Type-Options": "nosniff",
    "X-Frame-Options": "DENY",
    "Referrer-Policy": "strict-origin-when-cross-origin",
}
PRIVATE = re.compile(
    rb"/(?:Users|home|root|private/tmp|project-workspace)/|[A-Z]:\\Users\\|localhost|127\.0\.0\.1"
    rb"|-----BEGIN [A-Z ]*PRIVATE KEY-----|github_pat_|gh[pousr]_[a-zA-Z0-9]{20,}"
    rb"|(?:api[_-]?key|token|secret|password)\s*[:=]\s*[\"']?[a-zA-Z0-9_-]{16,}", re.I
)


def fetch(path, mime):
    # Direct loopback only. Never follow redirects or use environment proxies.
    conn = HTTPConnection(HOST, timeout=10)
    try:
        conn.request("GET", path)
        response = conn.getresponse()
        if response.status != 200 or response.getheader("Content-Type", "").split(";")[0] != mime:
            sys.exit(f"Expected {mime} at {path} (HTTP {response.status}). Check the local release build.")
        data = response.read()
    finally:
        conn.close()
    if path in ("/llms", "/llms.txt"):
        data = data.replace(f"http://{HOST}/".encode(), (SITE + "/").encode())
    if not data or PRIVATE.search(data):
        sys.exit(f"Empty or potentially sensitive response at {path}.")
    return data


class Links(HTMLParser):
    def handle_starttag(self, tag, attrs):
        for key, value in attrs:
            if key in ("href", "src", "poster") and value:
                check_link(value, tag == "a")


def check_link(value, navigation=False):
    url = urlsplit(urljoin(SITE + "/", value))
    if navigation and url.scheme == "https" and url.netloc == "github.com":
        return
    if navigation and re.fullmatch(r"https://zecblock\.com/(tx/[a-f0-9]{64}|block/[0-9]+)", value):
        return
    if f"{url.scheme}://{url.netloc}" != SITE or url.path not in ROUTES:
        sys.exit("Page references a missing local route or external asset. Check the local release build.")


def check(data):
    report = json.loads(data["/mainnet.json"])
    if hashlib.sha256(data["/mainnet.zko"]).hexdigest() != report["invoice"]["source_sha256"]:
        sys.exit("Invoice source differs from the mainnet report.")
    for target in (f'tx/{report["transaction_id"]}', f'block/{report["mined_height"]}'):
        if f'href="https://zecblock.com/{target}"'.encode() not in data["/mainnet"]:
            sys.exit("Explorer link differs from the mainnet report.")
    for path in HTML:
        html = data[path].decode()
        Links().feed(html)
        url = SITE + ALIASES.get(path, path)
        head = html.split("</head>")[0]
        if f'rel="canonical" href="{url}"' not in head or f'property="og:url" content="{url}"' not in head:
            sys.exit(f"Missing canonical URL on {path}.")
        if "{{" in head or 'name="twitter:card" content="summary_large_image"' not in head:
            sys.exit(f"Incomplete share card on {path}.")
        for tag in ('property="og:image"', 'name="twitter:image"'):
            if f'{tag} content="{SITE}/zkorchid-share.jpg"' not in head:
                sys.exit(f"Missing share image on {path}.")
    for url in re.findall(r"""url\(\s*['"]?([^'")\s]+)""", data["/style.css"].decode()):
        check_link(url)
    if data["/llms"] != data["/llms.txt"] or SITE.encode() not in data["/llms"]:
        sys.exit("Inconsistent guide or missing public links.")
    if not data["/runtime/zkorchid_bg.wasm"].startswith(b"\0asm"):
        sys.exit("Invalid WebAssembly header.")
    registry = {"/packages/" + item["name"]: item["source"].encode() for item in json.loads(data["/registry"])}
    if registry != {p: data[p] for p in TYPES if p.startswith("/packages/")}:
        sys.exit("Package routes and registry disagree.")
    names = [re.fullmatch(r"[a-f0-9]{64}  (.+)", line) for line in data[MANIFEST].decode().splitlines()]
    if not all(names) or sorted(m[1] for m in names) != sorted(ARCHIVES):
        sys.exit("Unexpected release manifest.")
    if MANIFEST.encode() not in data["/verification"]:
        sys.exit("Missing checksum link.")
    for page in ("/", "/downloads"):
        if any(f'href="{p}"'.encode() not in data[page] for p in REDIRECTS):
            sys.exit(f"Missing platform download on {page}.")


def config():
    headers = [{"source": "/(.*)", "headers": [{"key": k, "value": v} for k, v in SECURITY.items()]}]
    for path, mime in TYPES.items():
        if mime.startswith("text/"):
            mime += "; charset=utf-8"
        headers.append({"source": path, "headers": [{"key": "Content-Type", "value": mime}]})
    return {
        "outputDirectory": "public", "cleanUrls": True, "trailingSlash": False,
        "headers": headers,
        "redirects": [{"source": path, "destination": url, "permanent": False}
                      for path, url in REDIRECTS.items()],
    }


def export(out):
    if out.exists() and (not out.is_dir() or any(out.iterdir())):
        sys.exit("Choose an empty output directory.")
    data = {path: fetch(path, "text/html") for path in HTML}
    data.update({path: fetch(path, mime) for path, mime in TYPES.items()})
    check(data)
    urls = "".join(f"  <url><loc>{SITE}{path}</loc></url>\n" for path in PAGES)
    data["/sitemap.xml"] = ('<?xml version="1.0" encoding="UTF-8"?>\n'
                            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
                            + urls + "</urlset>\n").encode()
    data["/robots.txt"] = f"User-agent: *\nAllow: /\nSitemap: {SITE}/sitemap.xml\n".encode()
    for path, body in data.items():
        name = "index" if path == "/" else path[1:]
        if path in HTML:
            name += ".html"
        file = out / "public" / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(body)
    (out / "vercel.json").write_text(json.dumps(config(), indent=2) + "\n")
    print(f"Exported {len(data)} files and {len(REDIRECTS)} release redirects.")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    export(Path(sys.argv[1]))
