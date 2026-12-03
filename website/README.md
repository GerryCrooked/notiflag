# Website pages

The docs (`docs/de`, `docs/en`) and the integration pages (`website/integrations/de`, `/en`) are published
to notiflag.de as WordPress pages (`/doku/…`, `/en/docs/…`, `/integrationen/…`, `/en/integrations/…`).
The workflow `.github/workflows/website.yml` does this on every push to `main` that touches them.

- `build.mjs` renders the Markdown into the page shell of the legal pages (`shell/de.html`, `shell/en.html`:
  fonts, styles, header, footer) and writes `out/` plus a manifest per collection.
- `upload.py` creates or updates the pages (Polylang language and translations, Rank Math title,
  description and share image), leaves unchanged pages alone, then purges the SiteGround cache and sends the
  changed URLs to IndexNow.

Front matter used: `title`, `seo_title` (search result title, at most 60 characters; default
"title – Notiflag Doku"), `description` (120–155 characters), `slug`, `order`, `id` (same in both languages,
links the translations), `lang`.

## Run by hand

```bash
cd website && npm ci
node build.mjs docs && node build.mjs int
WP_USER=… WP_APP_PASSWORD=… python3 upload.py --status publish --finish
```

`--dry-run` shows what would be created or updated; `--only docs|int` limits it to one collection.

## Secrets

`WP_USER` and `WP_APP_PASSWORD`: a WordPress user with the Administrator role (Rank Math meta, cache purge,
IndexNow) and an application password made for this workflow only (Users → Profile → Application passwords).

The start pages (`/`, `/en/`) are Brizy pages and are edited in WordPress; this workflow does not touch them.
If the header or footer of the legal pages changes, copy their HTML into `shell/` again.
