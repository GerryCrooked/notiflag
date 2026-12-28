# Website pages

The docs (`docs/de`, `docs/en`) and the integration pages (`website/integrations/de`, `/en`) are published
to notiflag.de as WordPress pages (`/doku/…`, `/en/docs/…`, `/integrationen/…`, `/en/integrations/…`).
The workflow `.github/workflows/website.yml` does this on every push to `main` that touches them.

- `theme.mjs` and `theme*.css` hold the look of the whole site: styles, signal flags, header, footer.
- `build.mjs` renders the Markdown into that look and writes `out/` plus a manifest per collection. A new docs
  chapter must be added to `GROUPS` in this file, a new integration page to `RAW`; the build stops otherwise.
- `upload.py` creates or updates the pages (Polylang language and translations, Rank Math title,
  description and share image), leaves unchanged pages alone, then purges the SiteGround cache, checks that
  visitors get the new text and sends the changed URLs to IndexNow. When WordPress fails for a moment it tries
  again, and the log shows what came back. If visitors still get an old version, the run fails and says so: purge
  the cache in WordPress by hand (SiteGround Optimizer → Caching).

Front matter used: `title`, `seo_title` (search result title, at most 60 characters; default
"title – Notiflag Doku"), `description` (120–155 characters), `slug`, `order`, `id` (same in both languages,
links the translations), `lang`.

## Run by hand

```bash
cd website && npm ci
node build.mjs docs && node build.mjs int
WP_USER=… WP_APP_PASSWORD=… python3 upload.py --status publish --finish
python3 check-hreflang.py
```

`--dry-run` shows what would be created or updated; `--only docs|int` limits it to one collection.

## Secrets

`WP_USER` and `WP_APP_PASSWORD`: a WordPress user with the Administrator role (Rank Math meta, cache purge,
IndexNow) and an application password made for this workflow only (Users → Profile → Application passwords).

## Plugin for the translations

`wordpress/plugins/notiflag-link-translations/` adds the REST route `notiflag/v1/link-translations`. `upload.py` uses
it to link the German and the English page in Polylang, which Polylang free cannot do through the REST API. Without
the link a new page has no hreflang tags. After a rebuild of the site or a change to the plugin, zip the folder and
upload it under Plugins → Add → Upload, then activate it. If it is missing, publishing stops with HTTP 404.

## Server files (mu-plugins)

`wordpress/mu-plugins/` holds files that live on the server under `wp-content/mu-plugins/`. They cannot go
through the REST API, so the workflow does not copy them: after a rebuild of the site, upload them by hand
(SiteGround file manager or SFTP). The workflow never writes to `wp-content`, so it does not delete them either.

- `notiflag-hreflang.php` adds `hreflang="x-default"` pointing at the English page (Polylang free cannot).
  After publishing, the workflow runs `check-hreflang.py`: every page in the sitemap must have exactly one
  x-default link with the same href as its `en` link. If the file is missing on the server, this step fails.
- `notiflag-no-language-cookie.php` stops Polylang from setting the `pll_language` cookie; while it is set,
  SiteGround caches no page (`x-proxy-cache-info: SKIP_CACHE_SET_COOKIE`). Check after upload:
  `curl -sI https://notiflag.de/ | grep -i 'set-cookie\|x-proxy-cache'` (second request: HIT, no cookie).
- `notiflag-no-bunny-fonts.php` removes Brizy's `fonts.bunny.net` stylesheet and preconnect from the front end
  (Overpass in 18 styles, unused: the start pages only use the self-hosted Archivo and IBM Plex fonts).
  Check after upload and purging the SiteGround cache: `curl -s https://notiflag.de/ | grep -c bunny` must print 0.

### Start pages and legal pages

`node build.mjs site` writes what the workflow does not publish. It is pasted in WordPress by hand:

- `alarm/<lang>/00.html` to `10.html`: the embed blocks of the silent alarm pages (`/stiller-alarm/`,
  `/en/silent-alarm/`), texts in `alarm.mjs`. Both are Brizy pages like the start pages, one embed block per file,
  in that order: styles and header, the sections, then data, script and footer. The subdomains `stilleralarm.`,
  `stiller-alarm.`, `silentalarm.` and `silent-alarm.notiflag.de` redirect there, set up at the host.
  `node build.mjs alarm` writes the same pages as whole files to `out/alarm/` for a local preview.
- `home/<lang>/0.html` to `6.html`: the seven embed blocks of the Brizy start pages (`/`, `/en/`), texts in
  `home.mjs`. Block 0 keeps its two `application/ld+json` scripts at `<!--LD-->`. Block 6 is the footer, followed by
  the page script with the shop dialogs (only in Brizy) and `home/script.html`. That order matters.
- `shell/<lang>.html`: frame of the legal pages; their text goes into `<main class="legal">`.

## llms.txt

`llms.txt` is a guide for AI assistants (format: llmstxt.org) and is uploaded by hand to the web root
(`public_html/llms.txt`, served as https://notiflag.de/llms.txt). It may only link URLs that are in
https://notiflag.de/sitemap_index.xml. When pages are added, renamed or removed, update it and upload it again.
