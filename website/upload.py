#!/usr/bin/env python3
"""Publishes the pages built by build.mjs to notiflag.de as WordPress pages (Polylang + Rank Math).

Credentials: WP_USER and WP_APP_PASSWORD (a WordPress application password), or a file named by
WP_CRED with one line "user:application password".
Usage: upload.py [out-dir] [--status draft|publish] [--dry-run] [--only docs|int] [--finish]
Idempotent: pages are found by slug+parent+language and updated instead of duplicated; a page whose
content did not change is left alone. The German and English page with the same id are linked as
translations in Polylang. --finish purges the SiteGround cache and sends the changed
URLs to IndexNow (through Rank Math) when anything changed.
"""
import base64, json, os, sys, urllib.request, urllib.error, urllib.parse

SITE = "https://notiflag.de"
OG = {"de": f"{SITE}/wp-content/uploads/2026/11/og-de.png", "en": f"{SITE}/wp-content/uploads/2026/11/og-en.png"}
PARENT = {("docs", "de"): ("doku", "ueberblick"), ("docs", "en"): ("docs", "overview"),
          ("int", "de"): ("integrationen", "integrationen"), ("int", "en"): ("integrations", "integrations")}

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


def api(method, path, body=None, query=None):
    url = f"{SITE}/wp-json/{path}" + ("?" + urllib.parse.urlencode(query) if query else "")
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(url, data=data, method=method, headers={
        "Authorization": AUTH, "Content-Type": "application/json", "User-Agent": "notiflag-site-publisher"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.loads(r.read() or "null")
    except urllib.error.HTTPError as e:
        raise SystemExit(f"{method} {path}: HTTP {e.code} {e.read()[:500]!r}")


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
        res = api("POST", f"wp/v2/pages/{pid}" if pid else "wp/v2/pages", body, query={"lang": p["lang"]})
        pid = res["id"]
        changed.append(SITE + p["url"])
    api("POST", "rankmath/v1/updateMeta", {"objectType": "post", "objectID": pid, "meta": {
        "rank_math_title": p["seo_title"], "rank_math_description": p["description"],
        "rank_math_facebook_image": OG[p["lang"]], "rank_math_facebook_image_id": {"de": 53, "en": 54}[p["lang"]], "rank_math_twitter_use_facebook": "on"}})
    print("unchanged" if same else ("updated" if existed else "created"), pid, res.get("link"), res.get("lang", "?"))
    return pid


manifest = []
for f in sorted(os.listdir(out)):
    if f.startswith("manifest-") and (not only or f == f"manifest-{only}.json"):
        manifest += json.load(open(os.path.join(out, f)))

ids = {}
for coll in ("docs", "int"):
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

if finish and changed and not dry:
    for what, call in (("cache", lambda: api("PUT", "siteground-optimizer/v1/purge-cache", {})),
                       ("IndexNow", lambda: api("POST", "rankmath/v1/in/submitUrls", {"urls": "\n".join(changed)}))):
        try:
            call()
            print(f"{what}: done")
        except SystemExit as e:  # not fatal: the pages are published
            print(f"{what}: {e}")
print(f"{len(changed)} page(s) changed")
