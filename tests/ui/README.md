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
