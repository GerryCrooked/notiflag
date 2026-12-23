# Click tests of the web UI

Playwright drives the admin web UI of a freshly started server with an empty database (German UI,
silent alarm allowed, notification groups "Empfang" and "EDV"). The pipeline runs them in the job
`server`; on failure it keeps screenshots and traces as the artifact `ui-test-results`.

```sh
cargo build --release --manifest-path ../../server/Cargo.toml
npm ci
npx playwright install chromium        # or CHROMIUM_PATH=/usr/bin/chromium for the system's browser
npx playwright test
```

`NOTIFLAG_SERVER` points to another server binary, `UI_TEST_PORT` changes the port (18190).

Besides what each test checks, every page a test looks at must pass `checkPage` (fixtures.js):

- no errors or warnings in the browser console; a request a test refuses on purpose is announced
  with `page.expectRefused()`
- no visible `null`, `undefined` or `NaN`
- no unfilled `{placeholder}`, except in static help texts and in input placeholders that show a
  standard text
- no English in the German UI: words of the English texts that the German texts never use; names
  and words German uses as they are stand in `ENGLISH_ALLOWED`

`languages.spec.js` opens the rule pages and an import preview in all 12 languages. Each page must
pass `checkPage` and nothing may be cut off (buttons, chips, labels, headings, table heads, selects,
tabs) or overlap (tool rows, action rows, tabs). The screenshots land in `test-results/` and in the
report. Japanese, Korean and Chinese need a CJK font (Debian/Ubuntu: `fonts-noto-cjk`); without it
the browser draws empty boxes and the widths it measures are wrong.

`scripts/i18n-check.py` checks the language files themselves: same keys and placeholders as English,
no empty texts, valid plural forms with the categories each language needs.

`messages.spec.js` checks that a message ends as "Behoben" and a silent alarm with the "Entwarnung", each with
its own button.

`rules-page.spec.js` checks the page of the monitoring rules: list and editor side by side, recipients chosen on purpose,
unsaved changes, two admins, and half a window (960 px).

`rules-alarm.spec.js` checks the page of the silent alarm: the row "for everyone else", how an alarm runs in words, own
recipients and steps, and that a test alarm asks first and names the people it goes to.

`computers.spec.js` checks the overview of the computers (states, filters, sorting, what the refresh leaves alone) and the
installation page, which never shows the client token; `groups.spec.js` the groups and where they are used.

`sources.spec.js` checks the page Monitoring: connecting a source in three steps with an address shown only once, changing
and deleting it, the way to its rules, and the log that keeps focus and opened entries while new ones come in.

`frame.spec.js` checks the frame of the UI: menu, sub-pages and old addresses, the signs on the menu, the note while a
drill runs, the question before changes are dropped, a server that is gone, an add-on through `/ext.js`, the contrast of
the menu on light and dark brand colours, and that no page scrolls sideways at 1366 and 960 pixels.
