#!/usr/bin/env python3
"""Publishes the pages built by build.mjs to notiflag.de as WordPress pages (Polylang + Rank Math).

Credentials: WP_USER and WP_APP_PASSWORD (a WordPress application password), or a file named by
WP_CRED with one line "user:application password".
Usage: upload.py [out-dir] [--status draft|publish] [--dry-run] [--only docs|int|alarm] [--finish]
Idempotent: pages are found by slug+parent+language and updated instead of duplicated; a page whose
content did not change is left alone. The German and English page with the same id are linked as
translations in Polylang. A brief failure of WordPress is tried again. --finish purges the SiteGround
cache when anything changed, checks that visitors get the new text of every page (exit code 1 if not) and
sends the changed URLs to IndexNow (through Rank Math).
"""
import base64, html as htmllib, json, os, sys, time, urllib.request, urllib.error, urllib.parse
from concurrent.futures import ThreadPoolExecutor

SITE = "https://notiflag.de"
OG = {"de": f"{SITE}/wp-content/uploads/2026/11/og-de.png", "en": f"{SITE}/wp-content/uploads/2026/11/og-en.png"}
PARENT = {("docs", "de"): ("doku", "ueberblick"), ("docs", "en"): ("docs", "overview"),
          ("int", "de"): ("integrationen", "integrationen"), ("int", "en"): ("integrations", "integrations"),
          ("alarm", "de"): ("stiller-alarm", "stiller-alarm"), ("alarm", "en"): ("silent-alarm", "silent-alarm")}

args = sys.argv[1:]
out = args[0] if args and not args[0].startswith("--") else os.path.join(os.path.dirname(os.path.abspath(__file__)), "out")
status = args[args.index("--status") + 1] if "--status" in args else "draft"
dry = "--dry-run" in args
only = args[args.index("--only") + 1] if "--only" in args else None
finish = "--finish" in args
if os.environ.get("WP_USER") and os.environ.get("WP_APP_PASSWORD"):
    cred = os.environ["WP_USER"] + ":" + os.environ["WP_APP_PASSWORD"]
else:
    cred = open(os.environ["WP_CRED"]).read().strip()
AUTH = "Basic " + base64.b64encode(cred.encode()).decode()


WAITS = (5, 15, 45)  # seconds before each further try


def api(method, path, body=None, query=None, again=True):
    """again=False: never sent twice, for calls that must not happen twice."""
    url = f"{SITE}/wp-json/{path}" + ("?" + urllib.parse.urlencode(query) if query else "")
    data = json.dumps(body).encode() if body is not None else None
    for wait in (*WAITS, None) if again else (None,):
        req = urllib.request.Request(url, data=data, method=method, headers={
            "Authorization": AUTH, "Content-Type": "application/json", "User-Agent": "notiflag-site-publisher"})
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                text = r.read()
                try:
                    return json.loads(text or "null")
                except ValueError:  # a page instead of an answer: say what it was
                    problem = f"HTTP {r.status}, not JSON, {r.headers.get('Content-Type')}, {r.url.split('?')[0]}: {text[:300]!r}"
        except urllib.error.HTTPError as e:
            problem = f"HTTP {e.code} {e.read()[:500]!r}"
            if e.code != 429 and e.code < 500:
                wait = None  # a refusal stays one
        except OSError as e:  # no connection, timeout
            problem = f"{type(e).__name__}: {e}"
        if wait is None:
            raise SystemExit(f"{method} {path}: {problem}")
        print(f"{method} {path}: {problem} - trying again in {wait} s", flush=True)
        time.sleep(wait)


def find(slug, parent, lang):
    res = api("GET", "wp/v2/pages", query={"slug": slug, "parent": parent, "lang": lang, "status": "any",
                                           "context": "edit", "_fields": "id,slug,parent,status,lang,link,content,title,template"})
    return res[0] if res else None


changed = []


def put_page(p, parent):
    html = open(os.path.join(out, p["file"]), encoding="utf-8").read()
    wp_slug, root_slug = PARENT[(p["coll"], p["lang"])]
    slug = wp_slug if p["order"] == 1 else p["slug"]
    body = {"title": p["seo_title"].split(" | ")[0] if p["coll"] == "int" else p["title"],
            "slug": slug, "parent": parent, "status": status, "template": "nf-blank", "lang": p["lang"],
            "content": f"<!-- wp:html -->\n{html}\n<!-- /wp:html -->"}
    old = find(slug, parent, p["lang"])
    pid = old["id"] if old else None
    if dry:
        print("DRY", "update" if pid else "create", p["lang"], slug, "parent", parent); return pid or 0
    existed = bool(pid)
    same = old and old["content"]["raw"].strip() == body["content"].strip() and old["status"] == status \
        and old["title"]["raw"] == body["title"] and old.get("template") == "nf-blank"
    if same:
        res = old
    else:
        res = api("POST", f"wp/v2/pages/{pid}" if pid else "wp/v2/pages", body, query={"lang": p["lang"]}, again=bool(pid))
        pid = res["id"]
        changed.append(SITE + p["url"])
    og, og_id = p.get("og") or (OG[p["lang"]], {"de": 53, "en": 54}[p["lang"]])  # a page may bring its own share image
    api("POST", "rankmath/v1/updateMeta", {"objectType": "post", "objectID": pid, "meta": {
        "rank_math_title": p["seo_title"], "rank_math_description": p["description"],
        "rank_math_facebook_image": og, "rank_math_facebook_image_id": og_id, "rank_math_twitter_use_facebook": "on"}})
    print("unchanged" if same else ("updated" if existed else "created"), pid, res.get("link"), res.get("lang", "?"))
    return pid


manifest = []
for f in sorted(os.listdir(out)):
    if f.startswith("manifest-") and (not only or f == f"manifest-{only}.json"):
        manifest += json.load(open(os.path.join(out, f)))

ids = {}
for coll in ("docs", "int", "alarm"):
    for lang in ("de", "en"):
        pages = sorted([p for p in manifest if p["coll"] == coll and p["lang"] == lang], key=lambda p: p["order"])
        if not pages: continue
        root = put_page(pages[0], 0)
        ids[(coll, lang, pages[0]["id"])] = root
        for p in pages[1:]:
            ids[(coll, lang, p["id"])] = put_page(p, root)

if not dry:
    for (coll, lang, pid_), wid in ids.items():
        if lang == "de" and (coll, "en", pid_) in ids:
            # needs the plugin wordpress/plugins/notiflag-link-translations (HTTP 404 = not installed or not active)
            en = ids[(coll, "en", pid_)]
            if api("POST", "notiflag/v1/link-translations", {"de": wid, "en": en})["changed"]:
                print("linked", coll, pid_, wid, en)
                changed += [u for u in (SITE + p["url"] for p in manifest if p["coll"] == coll and p["id"] == pid_) if u not in changed]
json.dump({f"{k[0]}/{k[1]}/{k[2]}": v for k, v in ids.items()}, open(os.path.join(out, "wp-ids.json"), "w"), indent=1)


def plain(text):
    """WordPress writes quotes and apostrophes in its own way."""
    text = htmllib.unescape(text)
    for typographic, simple in (("\u2018", "'"), ("\u2019", "'"), ("\u201c", '"'), ("\u201d", '"')):
        text = text.replace(typographic, simple)
    return " ".join(text.split())


def outdated(p):
    """What a visitor gets, with the cache in front of it. None: the page as built."""
    want = plain(open(os.path.join(out, p["file"]), encoding="utf-8").read())
    try:
        req = urllib.request.Request(SITE + p["url"], headers={"User-Agent": "notiflag-site-publisher"})
        with urllib.request.urlopen(req, timeout=30) as r:
            return None if want in plain(r.read().decode("utf-8", "replace")) else f"old text (cache: {r.headers.get('x-proxy-cache')})"
    except OSError as e:
        return str(e)


def purge():
    try:
        print("cache purged:", api("PUT", "siteground-optimizer/v1/purge-cache", {}))
    except SystemExit as e:  # the check below shows whether it matters
        print(f"cache: {e}")


stale = {}
if finish and status == "publish" and not dry:
    if changed:
        purge()
    left = manifest
    for wait in (*WAITS, None):
        with ThreadPoolExecutor(4) as pool:
            stale = {p["url"]: why for p, why in zip(left, pool.map(outdated, left)) if why}
        if not stale or wait is None:
            break
        print(f"{len(stale)} page(s) not up to date for visitors yet, purging again and checking in {wait} s", flush=True)
        purge()
        time.sleep(wait)
        left = [p for p in left if p["url"] in stale]
    print(f"{len(manifest) - len(stale)}/{len(manifest)} pages up to date for visitors")
if finish and changed and not dry:
    try:
        api("POST", "rankmath/v1/in/submitUrls", {"urls": "\n".join(changed)})
        print("IndexNow: done")
    except SystemExit as e:  # not fatal: the pages are published
        print(f"IndexNow: {e}")
print(f"{len(changed)} page(s) changed")
if stale:
    for url, why in stale.items():
        print(f"FAIL {SITE}{url}: {why}")
    sys.exit("The pages are published, but visitors still get an old version: purge the cache in WordPress (SiteGround Optimizer, Caching).")
