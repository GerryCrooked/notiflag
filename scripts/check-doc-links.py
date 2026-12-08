#!/usr/bin/env python3
"""Fetches every external link in docs/ and integrations/ (Markdown files) and reports dead ones.

    python3 scripts/check-doc-links.py            # report only, always exits 0
    python3 scripts/check-doc-links.py --strict   # exits 1 if a link is dead

dead      HTTP 404/410, unknown host, or a redirect to the start page or a login
unclear   rate limit, access denied, server error, timeout: says nothing about the link
anchor    the page answers but has no element with the #anchor (pages built with JavaScript excluded)

Example addresses and links into this repository are skipped. Standard library only.
"""
import argparse
import concurrent.futures
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
LINK = re.compile(r"\]\((https?://[^\s)]+)\)")
SKIP_HOST = re.compile(r"(^|\.)(example(\.\w+)?|localhost|local)$|^[\d.]+$|[<>]")
SKIP_URL = ("https://github.com/GerryCrooked/notiflag",)
AGENT = "notiflag-doc-link-check/1.0"


def collect():
    links = {}
    for top in ("docs", "integrations"):
        for folder, _, names in os.walk(os.path.join(ROOT, top)):
            for name in sorted(names):
                if not name.endswith(".md"):
                    continue
                path = os.path.join(folder, name)
                with open(path, encoding="utf-8") as f:
                    text = re.sub(r"```.*?```", "", f.read(), flags=re.S)
                for url in LINK.findall(text):
                    host = urllib.parse.urlsplit(url).hostname or ""
                    if not SKIP_HOST.search(host) and not url.startswith(SKIP_URL):
                        links.setdefault(url, set()).add(os.path.relpath(path, ROOT))
    return links


def fetch(url):
    """(HTTP status, final address, body)"""
    req = urllib.request.Request(url, headers={"User-Agent": AGENT, "Accept": "text/html,*/*"})
    with urllib.request.urlopen(req, timeout=30) as res:
        return res.status, res.geturl(), res.read(5_000_000).decode("utf-8", "replace")


def check(url):
    page, _, anchor = url.partition("#")
    for attempt in (1, 2):
        try:
            _, final, body = fetch(page)
            break
        except urllib.error.HTTPError as e:
            if e.code in (404, 410):
                return "dead", f"HTTP {e.code}"
            problem = f"HTTP {e.code}"
        except (OSError, ValueError) as e:
            if "Name or service not known" in str(e):
                return "dead", "unknown host"
            problem = str(e) or type(e).__name__
        if attempt == 2:
            return "unclear", problem
        time.sleep(5)
    old, new = urllib.parse.urlsplit(page), urllib.parse.urlsplit(final)
    if re.search(r"/(log-?in|sign-?in)\b", new.path, re.I) and not re.search(r"log-?in|sign-?in", old.path, re.I):
        return "dead", f"redirects to a login: {new.hostname}"
    # shorter than the linked path and a prefix of it, or the bare host: the page is gone
    depth = [len([p for p in u.path.split("/") if p]) for u in (old, new)]
    if final != page and depth[0] > 1 and (depth[1] <= 1 or old.path.startswith(new.path.rstrip("/") + "/")):
        if old.path.rstrip("/") != new.path.rstrip("/"):
            return "dead", f"redirects to an overview page: {final}"
    if anchor and len(body) > 20_000 and not re.search(r"""(?:id|name)=["']?""" + re.escape(anchor) + r"""["'\s>]""", body):
        return "anchor", f"#{anchor} not found"
    return "ok", ""


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--strict", action="store_true", help="exit 1 if a link is dead")
    args = ap.parse_args()
    links = collect()
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        results = dict(zip(links, pool.map(check, links)))
    count = {k: sum(r[0] == k for r in results.values()) for k in ("ok", "dead", "anchor", "unclear")}
    lines = ["## External links in the documentation", "",
             f"{len(links)} links: " + ", ".join(f"{n} {k}" for k, n in count.items()), ""]
    if count["ok"] < len(links):
        lines += ["| Result | Link | Reason | Used in |", "|---|---|---|---|"]
        for kind in ("dead", "anchor", "unclear"):
            lines += [f"| {kind} | {u} | {r[1]} | {', '.join(sorted(links[u]))} |"
                      for u, r in sorted(results.items()) if r[0] == kind]
    report = "\n".join(lines)
    print(report)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
            f.write(report + "\n")
        for u, r in results.items():
            if r[0] in ("dead", "anchor"):
                print(f"::warning::{r[0]} link {u} ({r[1]})")
    return 1 if args.strict and count["dead"] else 0


if __name__ == "__main__":
    sys.exit(main())
