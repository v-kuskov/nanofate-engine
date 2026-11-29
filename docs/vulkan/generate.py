import base64
import os
import posixpath
import re
import subprocess
import sys
import urllib.parse
import urllib.request
from html import unescape as html_unescape

from bs4 import BeautifulSoup

BASE = "https://docs.vulkan.org/spec/latest/"
ROOT = "docs/vulkan"
UA = {"User-Agent": "spec-mirror/1.0 (local documentation import)"}


def fetch(url):
    req = urllib.request.Request(url, headers=UA)
    with urllib.request.urlopen(req, timeout=120) as r:
        return r.read()


def rel_url(url):
    p = urllib.parse.urlparse(url)
    return p.path.lstrip("/") if p.netloc == "docs.vulkan.org" else None


def under_base(url):
    r = rel_url(url)
    return r is not None and r.startswith("spec/latest/")


def md_rel(rel):
    rel = posixpath.relpath(rel, "spec/latest")
    return posixpath.splitext(rel)[0] + ".md"


def sanitize(article):
    for a in article.find_all("a"):
        if not a.get_text(strip=True) and not a.find(True):
            a.decompose()
    for a in article.find_all("a"):
        if a.find("a"):
            a.unwrap()
    for a in article.find_all("a"):
        if not a.get("href"):
            a.unwrap()
    for w in article.find_all("wbr"):
        w.decompose()
    for dl in article.find_all("dl"):
        if not dl.find("dd"):
            for dt in dl.find_all("dt"):
                dt.name = "p"
            dl.unwrap()
    for span in article.find_all("span"):
        span.unwrap()
    for div in article.find_all("div"):
        div.unwrap()
    for tag in article.find_all(True):
        keep = {}
        if tag.name == "a" and tag.get("href"):
            keep["href"] = tag["href"]
        if tag.name == "img" and tag.get("src"):
            keep["src"] = tag["src"]
            if tag.get("alt"):
                keep["alt"] = tag["alt"]
        if re.fullmatch(r"h[1-6]", tag.name) and tag.get("id"):
            keep["id"] = tag["id"]
        tag.attrs = keep


def main():
    queue = [BASE + "index.html"]
    seen = {}
    while queue:
        url = queue.pop(0)
        key = rel_url(url)
        if key in seen:
            continue
        data = fetch(url)
        seen[key] = data
        soup = BeautifulSoup(data, "html.parser")
        for a in soup.find_all("a", href=True):
            u = urllib.parse.urljoin(url, a["href"].split("#")[0])
            if u.endswith(".html") and under_base(u) and rel_url(u) not in seen:
                queue.append(u)
        print(f"fetched {key} ({len(data)} bytes, queue {len(queue)})", flush=True)

    os.makedirs(ROOT, exist_ok=True)
    version = ""
    for key, data in sorted(seen.items()):
        soup = BeautifulSoup(data, "html.parser")
        article = soup.find("article", class_="doc") or soup.body
        for tag in article.find_all(["script", "style", "nav"]):
            tag.decompose()
        for svg in article.find_all("svg"):
            lab = svg.get("aria-label")
            if lab:
                code = soup.new_tag("code")
                code.string = lab
                svg.replace_with(code)
            else:
                svg.decompose()
        for img in article.find_all("img", src=True):
            src = img["src"]
            if src.startswith("data:image"):
                lab = ""
                try:
                    raw = base64.b64decode(src.split(",", 1)[1]).decode("utf-8", "ignore")
                    m = re.search(r'aria-label="([^"]*)"', raw)
                    lab = html_unescape(m.group(1) if m else "")
                except Exception:
                    pass
                code = soup.new_tag("code")
                code.string = lab
                img.replace_with(code)
        page_dir = posixpath.dirname(md_rel(key))
        page_url = "https://docs.vulkan.org/" + key

        for img in article.find_all("img", src=True):
            img["src"] = urllib.parse.urljoin(page_url, img["src"])

        for a in article.find_all("a", href=True):
            href = a["href"]
            frag = ""
            if "#" in href:
                href, frag = href.split("#", 1)
                frag = "#" + frag
            if not href:
                continue
            u = urllib.parse.urljoin(page_url, href)
            if under_base(u):
                a["href"] = posixpath.relpath(md_rel(rel_url(u)), page_dir) + frag
            else:
                a["href"] = u + frag

        sanitize(article)
        html = article.decode_contents()
        tmp = os.path.join(ROOT, "_tmp.html")
        with open(tmp, "w", encoding="utf-8") as f:
            f.write(html)
        out = os.path.join(ROOT, md_rel(key))
        os.makedirs(os.path.dirname(out), exist_ok=True)
        r = subprocess.run(
            ["pandoc", tmp, "-f", "html+raw_html", "-t", "markdown+raw_html", "--wrap=none", "-o", out],
            capture_output=True, text=True,
        )
        os.remove(tmp)
        if r.returncode != 0:
            print(f"  pandoc failed {key}: {r.stderr[:300]}", flush=True)
        else:
            print(f"  -> {out} ({os.path.getsize(out)} bytes)", flush=True)
        if version == "":
            m = re.search(r"Vulkan (1\.\d+\.\d+) API specification", str(article))
            version = m.group(1) if m else ""

    with open(os.path.join(ROOT, "README.md"), "w", encoding="utf-8") as f:
        f.write(
            "# Vulkan Specification\n\n"
            f"Vulkan API specification version {version or '1.4.x'} (with all registered "
            "extensions). Superset of Vulkan 1.3.\n\n"
            "Source: https://docs.vulkan.org/spec/latest/ (KhronosGroup/Vulkan-Docs, "
            "Apache-2.0). Converted from the official HTML build with pandoc to pure "
            "markdown (pandoc dialect: grid/pipe tables, definition lists, `{#id}` "
            "heading anchors). Tags with no markdown equivalent are retained as raw "
            "HTML. Regenerate with `python docs/vulkan/generate.py` from the repository "
            "root; requires pandoc and beautifulsoup4.\n"
        )
    print(f"done: {len(seen)} pages")


if __name__ == "__main__":
    sys.exit(main())
