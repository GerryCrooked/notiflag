#!/usr/bin/env python3
"""Checks every page in the notiflag.de sitemap for hreflang="x-default" pointing at the English page.

x-default comes from wordpress/mu-plugins/notiflag-hreflang.php; this fails when that file is missing on
the server (for example after the site was rebuilt). Exit code 1 if any page fails.
Usage: check-hreflang.py [site]
"""
import re, sys, urllib.request

SITE = sys.argv[1].rstrip("/") if len(sys.argv) > 1 else "https://notiflag.de"


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": "notiflag-site-publisher", "Cache-Control": "no-cache"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read().decode("utf-8", "replace")


def locs(xml):
    return re.findall(r"<loc>\s*([^<\s]+)\s*</loc>", xml)


pages = [u for s in locs(get(f"{SITE}/sitemap_index.xml")) for u in locs(get(s))
         if not re.search(r"\.(png|jpe?g|webp|gif|svg)$", u, re.I)]
failed = 0
for url in pages:
    links = {}
    for tag in re.findall(r"<link[^>]+hreflang=[^>]*>", get(url)):
        lang, href = re.search(r'hreflang="([^"]+)"', tag), re.search(r'href="([^"]+)"', tag)
        if lang and href:
            links.setdefault(lang.group(1), []).append(href.group(1))
    xd, en = links.get("x-default", []), links.get("en", [])
    if len(xd) != 1 or len(en) != 1 or xd != en:
        failed += 1
        print(f"FAIL {url}: x-default={xd} en={en}")
print(f"{len(pages) - failed}/{len(pages)} pages have x-default = en")
sys.exit(1 if failed or not pages else 0)
