// Settings → "Server not reachable" (0.13): off by default, fields greyed out
// until the box is ticked, the time until it shows with the client's waiting times, targets with
// local/external, texts per cause with a preview, saving and loading, and what desktops get in
// display.offline.
const { test, expect, signIn, checkPage } = require('./fixtures');

test('message when the server is not reachable', async ({ page, request, api }) => {
  const settings = async () => (await api.get('/api/admin/settings')).json();
  const state = async (computer) => {
    const res = await request.get('/api/client/state', {
      params: { user: 'FIRMA\\anna', computer },
      headers: { Authorization: `Bearer ${process.env.UI_TEST_CLIENT}` },
    });
    expect(res.ok()).toBeTruthy();
    return (await res.json()).display.offline;
  };
  // Off by default; desktops get the block anyway, switched off.
  const before = await settings();
  expect([before.offline_enabled, before.offline_after_value, before.offline_after_unit, before.offline_severity])
    .toEqual([false, 3, 'minutes', 'warning']);
  expect((await state('PC-01')).enabled).toBe(false);
  // An admin recipient by computer name, put in through the API (the picker is tested elsewhere).
  expect((await api.put('/api/admin/settings', { data: { ...before, offline_admin_recipients: ['host:ADM-*'] } })).ok()).toBeTruthy();

  await signIn(page);
  await page.goto('/#settings/offline');
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Server nicht erreichbar', exact: true })).toBeVisible();
  const box = page.getByLabel('Meldung anzeigen, wenn der Server nicht erreichbar ist');
  await expect(box).not.toBeChecked();
  for (const id of ['#sOfflineValue', '#sOfflineUnit', '#sOfflineSeverity', '#sOfflineTitle', '#sOfflineMessage', '#sOfflineAdminTitle']) {
    await expect(page.locator(id)).toBeDisabled();
  }
  await expect(page.locator('#sOfflineAdd')).toBeDisabled();

  await box.check();
  await expect(page.locator('#sOfflineTitle')).toBeEnabled();
  await expect(page.locator('#sOfflineValue')).toHaveValue('3');
  // Preview with the standard texts of the server language, per cause; none says IT knows.
  const preview = page.locator('#sOfflinePreview');
  const cause = page.locator('#sOfflineCauses [aria-pressed="true"]');
  const open = (key) => page.locator(`#sOfflineCauses [data-cause="${key}"]`).click();
  await expect(preview).toHaveClass(/warning/);
  await expect(preview).toHaveText(/^Einschränkung: Keine Netzwerkverbindung\s+–\s+Dieser PC hat keine Netzwerkverbindung\. Bitte Kabel oder WLAN prüfen\./);
  for (const [value, text] of [
    ['dns', /^Einschränkung: Störung der Namensauflösung\s+–\s+Die Namensauflösung \(DNS\) ist gestört\./],
    ['local_network', /^Einschränkung: Netzwerkstörung\s+–\s+Netzwerkstörung in diesem Bereich\./],
    ['internet', /^Einschränkung: Internetstörung\s+–\s+Das Internet ist gestört\. Interne Systeme laufen weiter\./],
    ['unknown', /^Einschränkung: Verbindungsstörung\s+–\s+Die Verbindung zum Statusserver ist unterbrochen\./],
    ['server_only', /^Einschränkung: Notiflag-Server nicht erreichbar/],
  ]) {
    await open(value);
    await expect(cause).toHaveAttribute('data-cause', value);
    await expect(preview).toHaveText(text);
    await expect(preview).not.toContainText('informiert');
  }
  await expect(page.locator('#sOfflineCauses button')).toHaveCount(6);
  // Laptops: hiding and "nothing when away" are on by default; every cause shows a message.
  const dismiss = page.getByLabel('Benutzer dürfen die Meldung ausblenden');
  const away = page.getByLabel('Unterwegs nichts anzeigen');
  await expect(dismiss).toBeChecked();
  await expect(away).toBeChecked();
  await expect(preview.locator('.dismiss')).toHaveText('× Ausblenden');
  await dismiss.uncheck();
  await expect(preview.locator('.dismiss')).toHaveCount(0);
  await away.uncheck();
  const show = (key) => page.locator(`[data-offline-cause="${key}"]`);
  for (const key of ['no_network', 'dns', 'local_network', 'internet', 'unknown', 'server_only']) await expect(show(key)).toBeChecked();
  // Switched off: said in the list and instead of the preview.
  await open('no_network');
  await show('no_network').uncheck();
  await expect(cause).toContainText('Aus: zeigt nichts');
  await expect(preview).toHaveText('Aus: zeigt nichts');
  // Attempts: the hint shows the time with the waiting times of the client (5 + 10 + 15 + 20 s;
  // for 20: 5 + … + 60 = 390 s, then 7 × 60 s = 810 s).
  const hint = page.locator('#sOfflineEta');
  // Minutes: with up to 45 seconds until a computer notices.
  await expect(hint).toHaveText('Erscheint etwa 3 bis 4 Minuten nach dem Ausfall.');
  await page.locator('#sOfflineUnit').selectOption('attempts');
  await page.locator('#sOfflineValue').fill('5');
  await expect(hint).toHaveText('5 Versuche dauern mindestens 50 Sekunden.');
  await page.locator('#sOfflineValue').fill('20');
  await expect(hint).toHaveText('20 Versuche dauern mindestens 14 Minuten.');
  await page.locator('#sOfflineValue').fill('5');
  // Own texts with {since}: the preview fills in the time.
  await page.locator('#sOfflineSeverity').selectOption('error');
  await open('unknown');
  await page.locator('#sOfflineTitle').fill('Netz weg');
  await page.locator('#sOfflineMessage').fill('Seit {since} keine Verbindung. Bitte nicht anrufen.');
  await expect(preview).toHaveClass(/error/);
  await expect(preview).toHaveText(/^Störung: Netz weg\s+–\s+Seit \d\d:\d\d keine Verbindung\./);
  await open('internet');
  // {since} in a title becomes the time as well (feedback 20.12.).
  await page.locator('#sOfflineInternetTitle').fill('Internet weg seit {since}');
  await expect(preview).toHaveText(/^Störung: Internet weg seit \d\d:\d\d\s+–\s+Das Internet ist gestört\./);
  await page.locator('#sOfflineInternetTitle').fill('Internet weg');
  await expect(preview).toHaveText(/^Störung: Internet weg\s+–\s+Das Internet ist gestört\./);
  // Targets: a name is optional; the second row suggests "external". Up to five, then no more.
  const rows = page.locator('#sOfflineChecks .checkrow');
  const add = page.locator('#sOfflineAdd');
  await expect(rows).toHaveCount(0);
  for (let n = 1; n <= 5; n += 1) { await add.click(); await expect(rows).toHaveCount(n); }
  await expect(add).toBeHidden();
  await page.getByRole('button', { name: 'Ziel 5 entfernen' }).click();
  await expect(rows).toHaveCount(4);
  await expect(add).toBeVisible();
  await expect(rows.nth(0).locator('select')).toHaveValue('local');
  await expect(rows.nth(1).locator('select')).toHaveValue('external');
  await rows.nth(0).locator('input').nth(0).fill('Domain-Controller');
  await rows.nth(0).locator('input').nth(1).fill('DC01.firma.local:445');
  await rows.nth(1).locator('input').nth(1).fill('https://www.example.com');
  await rows.nth(3).locator('input').nth(1).fill('10.0.0.10:445');
  // A target that is neither host:port nor a web address is refused, naming the row and marking
  // the field (feedback 20.12.); nothing is sent.
  const bad = rows.nth(2).locator('input').nth(1);
  await rows.nth(2).locator('input').nth(0).fill('nur-ein-name');
  const msg = page.locator('#settingsMsg');
  await page.locator('#setSave').click();
  await expect(msg).toHaveText('Nicht gespeichert: Bitte prüf die markierten Eingaben.');
  expect((await settings()).offline_enabled).toBe(false);
  await expect(bad).toHaveAttribute('aria-invalid', 'true');
  await expect(bad).toBeFocused();
  // The reason also stands right below the row, in view with the field, until something is typed.
  const reason = rows.nth(2).locator('.msg');
  await expect(reason).toHaveText('Ein Prüfziel muss Host:Port oder eine Webadresse mit http:// oder https:// sein');
  await expect(reason).toBeInViewport();
  await expect(page.locator('#sOfflineChecks .msg:visible')).toHaveCount(1);
  await bad.fill('fs01');
  await expect(reason).toBeHidden();
  await expect(bad).not.toHaveAttribute('aria-invalid');
  await page.locator('#setSave').click();
  await expect(reason).toBeVisible();
  await rows.nth(2).locator('input').nth(0).fill('');
  await bad.fill('');
  await page.locator('#setSave').click();
  await expect(msg).toHaveText('Gespeichert.');
  await expect(bad).not.toHaveAttribute('aria-invalid');
  // The server refuses such a target as well (API, other clients).
  const refused = await api.put('/api/admin/settings', { data: { ...(await settings()), offline_checks: [{ name: 'x', target: 'nur-ein-name', scope: 'local' }] } });
  expect(refused.status()).toBe(400);
  await checkPage(page, request, 'offline settings');

  // Saved as entered, normalised by the server.
  const s = await settings();
  expect([s.offline_enabled, s.offline_after_value, s.offline_after_unit, s.offline_severity, s.offline_title])
    .toEqual([true, 5, 'attempts', 'error', 'Netz weg']);
  expect(s.offline_checks).toEqual([
    { name: 'Domain-Controller', target: 'dc01.firma.local:445', scope: 'local' },
    { name: 'https://www.example.com', target: 'https://www.example.com', scope: 'external' },
    { name: '10.0.0.10:445', target: '10.0.0.10:445', scope: 'local' },
  ]);
  expect([s.offline_internet_title, s.offline_dns_title]).toEqual(['Internet weg', '']);
  expect(s.offline_admin_recipients).toEqual(['host:ADM-*']);
  expect([s.offline_dismiss, s.offline_quiet_away, s.offline_off]).toEqual([false, false, ['no_network']]);
  // Desktops: everything they need while the server is away; admin texts only for admins.
  const desk = await state('PC-01');
  expect(desk).toMatchObject({ enabled: true, after_value: 5, after_unit: 'attempts', severity: 'error', title: 'Netz weg', admin: false, admin_title: '' });
  expect(desk.checks).toHaveLength(3);
  expect(desk).toMatchObject({ dismiss: false, quiet_away: false, off: ['no_network'] });
  // Texts per cause: own ones, else the standard ones of the server language.
  expect(desk.causes.internet.title).toBe('Internet weg');
  expect(desk.causes.no_network).toEqual({ title: 'Keine Netzwerkverbindung', message: 'Dieser PC hat keine Netzwerkverbindung. Bitte Kabel oder WLAN prüfen. Wenn das nicht hilft, bitte bei der IT melden.' });
  expect(desk.causes.dns.title).toBe('Störung der Namensauflösung');
  const admin = await state('ADM-07');
  expect(admin).toMatchObject({ admin: true, admin_title: 'Notiflag-Server nicht erreichbar' });
  expect(admin.admin_message).toContain('{since}');

  // Loaded again after a reload.
  await page.reload();
  await expect(box).toBeChecked();
  await expect(page.locator('#sOfflineUnit')).toHaveValue('attempts');
  await expect(dismiss).not.toBeChecked();
  await expect(away).not.toBeChecked();
  await expect(show('no_network')).not.toBeChecked();
  await expect(show('dns')).toBeChecked();
  await expect(page.locator('#sOfflineValue')).toHaveValue('5');
  await expect(page.locator('#sOfflineTitle')).toHaveValue('Netz weg');
  await expect(rows.nth(0).locator('input').nth(1)).toHaveValue('dc01.firma.local:445');
  await expect(rows.nth(1).locator('select')).toHaveValue('external');
  await expect(rows.nth(2).locator('select')).toHaveValue('local');
  await expect(page.locator('#sOfflineInternetTitle')).toHaveValue('Internet weg');
  await expect(hint).toContainText('5 Versuche');
  await expect(rows).toHaveCount(3);

  // Switched off: fields greyed out again, desktops get it off, the rest is kept.
  await box.uncheck();
  await expect(page.locator('#sOfflineTitle')).toBeDisabled();
  await page.locator('#setSave').click();
  await expect(msg).toHaveText('Gespeichert.');
  expect((await state('ADM-07')).enabled).toBe(false);
  expect((await state('ADM-07')).admin).toBe(false);
  expect((await settings()).offline_title).toBe('Netz weg');
  // Limits on the server, like the other display settings.
  const limits = await settings();
  const put = async (data) => (await (await api.put('/api/admin/settings', { data: { ...limits, ...data } })).json());
  expect((await put({ offline_after_unit: 'minutes', offline_after_value: 500 })).offline_after_value).toBe(60);
  expect((await put({ offline_after_unit: 'attempts', offline_after_value: 1 })).offline_after_value).toBe(2);
  expect((await put({ offline_after_unit: 'minutes', offline_after_value: 3, offline_checks: [] })).offline_checks).toEqual([]);
});

// Without admin recipients nobody hears that only the server is down: the field must not say "Alle".
test('no admin recipients: a warning at the field and in the list of causes', async ({ page, request, api }) => {
  const before = await (await api.get('/api/admin/settings')).json();
  const put = async (data) => expect((await api.put('/api/admin/settings', { data })).ok()).toBeTruthy();
  await put({ offline_enabled: true, offline_off: [], offline_admin_recipients: [], alarm_targets: [] });
  try {
    await signIn(page);
    await page.goto('/#settings/offline');
    await page.reload();
    const heading = page.locator('[data-cause="server_only"]');
    const short = heading.getByText('kein Empfänger gewählt');
    const warning = page.getByText('Fällt nur dieser Server aus, erfährt es niemand. Wähle mindestens einen Empfänger.');
    const field = page.locator('#sOfflineAdmins');
    const chips = field.locator('.chips');
    // The list says it; with the cause chosen, the field does as well.
    await expect(short).toBeVisible();
    await expect(warning).toBeHidden();
    await heading.click();
    await expect(warning).toBeVisible();
    await expect(chips).toHaveText('Noch niemand gewählt');
    await checkPage(page, request, 'no admin recipients');
    // At once with every change, without saving.
    await field.locator('select').selectOption('host');
    await field.locator('input:visible').fill('ADM-*');
    await expect(warning).toBeHidden();
    await field.getByRole('button', { name: '+' }).click();
    await expect(chips).toContainText('ADM-*');
    await expect(chips).not.toContainText('Noch niemand gewählt');
    for (const el of [warning, short]) await expect(el).toBeHidden();
    await chips.getByRole('button').click();
    await expect(chips).toHaveText('Noch niemand gewählt');
    for (const el of [warning, short]) await expect(el).toBeVisible();
    // On a narrow window both fit in full.
    const size = page.viewportSize();
    await page.setViewportSize({ width: 400, height: 800 });
    for (const el of [heading, short, warning]) {
      await el.scrollIntoViewIfNeeded();
      const b = await el.boundingBox();
      expect(b.x).toBeGreaterThanOrEqual(0);
      expect(b.x + b.width).toBeLessThanOrEqual(400);
      expect(await el.evaluate((e) => e.scrollWidth <= e.clientWidth || getComputedStyle(e).display === 'inline')).toBe(true);
    }
    await page.screenshot({ path: test.info().outputPath('narrow.png') });
    await page.setViewportSize(size);
    // Only while the cause and the whole message are on.
    const cause = page.locator('[data-offline-cause="server_only"]');
    await cause.uncheck();
    for (const el of [warning, short]) await expect(el).toBeHidden();
    await cause.check();
    for (const el of [warning, short]) await expect(el).toBeVisible();
    const on = page.locator('#sOfflineEnabled');
    await on.uncheck();
    for (const el of [warning, short]) await expect(el).toBeHidden();
    await on.check();
    // Saving works all the same.
    await page.locator('#sOfflineValue').fill('7');
    await page.locator('#setSave').click();
    await expect(page.locator('#settingsMsg')).toHaveText('Gespeichert.');
    await expect(warning).toBeVisible();
    // Everywhere else an empty choice keeps its meaning.
    await page.locator('#nav [data-tab="rules"]').click();
    await page.locator('#rulesNav [data-sub="alarm"]').click();
    await expect(page.locator('#sAlarmTargets .chips')).toHaveText('Alle×');
    await expect(page.locator('#arSources .chips')).toHaveText('Noch niemand gewählt');
    await page.locator('#nav [data-tab="deploy"]').click();
    await page.locator('#deployNav [data-sub="groups"]').click();
    await page.locator('#teamNew').click();
    await expect(page.locator('#tTargets .chips')).toHaveText('Noch keine Mitglieder');
    await page.locator('#nav [data-tab="incidents"]').click();
    await page.locator('#messageNew').click();
    await expect(page.locator('#iTargets .chips')).toContainText('Noch niemand gewählt');
    await expect(page.locator('#iTiles [aria-pressed="true"]')).toHaveCount(0);
  } finally {
    await put(before);
  }
});

// After an update of the server an open page is the old one: it says so, and what it does not
// know or never loaded is not reset when it saves.
test('a page from before an update', async ({ page, api }) => {
  const settings = async () => (await api.get('/api/admin/settings')).json();
  const before = await settings();
  const checks = [{ name: 'DC', target: 'dc01:445', scope: 'local' }];
  const put = async (data) => expect((await api.put('/api/admin/settings', { data })).ok()).toBeTruthy();
  await put({ offline_enabled: true, offline_quiet_away: false, offline_checks: checks });
  try {
    const { offline_enabled, offline_quiet_away, offline_checks, ...old } = await settings();
    await put({ ...old, subtitle: 'Alt' });
    expect(await settings()).toMatchObject({ subtitle: 'Alt', offline_enabled: true, offline_quiet_away: false, offline_checks: checks });

    await signIn(page);
    await page.goto('/#settings/offline');
    await page.reload();
    const note = page.locator('#newPage');
    await expect(page.locator('#sOfflineChecks input').nth(1)).toHaveValue('dc01:445');
    await expect(note).toBeHidden();
    // The same page, another web UI on the server. The route stays until the end: taking it away
    // while an answer is still on its way fails the test.
    const meta = await (await api.get('/api/meta')).json();
    let newer = true;
    await page.route('**/api/meta', (route) => (newer ? route.fulfill({ json: { ...meta, signed_in: true, ui: 'newer' } }) : route.continue()));
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    await expect(note).toContainText('Notiflag wurde aktualisiert.');
    // On a narrow window text and button fit in full.
    await page.setViewportSize({ width: 400, height: 800 });
    const button = note.getByRole('button', { name: 'Neu laden', exact: true });
    await button.scrollIntoViewIfNeeded();
    for (const el of [note, note.locator('span'), button]) {
      const b = await el.boundingBox();
      expect(b.x).toBeGreaterThanOrEqual(0);
      expect(b.x + b.width).toBeLessThanOrEqual(400);
      expect(await el.evaluate((e) => e.scrollWidth <= e.clientWidth || getComputedStyle(e).display === 'inline')).toBe(true);
    }
    await page.screenshot({ path: test.info().outputPath('narrow.png') });
    newer = false;
    await page.getByRole('button', { name: 'Neu laden', exact: true }).click();
    await expect(page.locator('#sOfflineChecks input').nth(1)).toHaveValue('dc01:445');
    await expect(note).toBeHidden();
  } finally {
    await put(before);
  }
});

// Another page starts at its top, also when the one before was scrolled down (feedback 22.12.).
test('changing the page starts at the top', async ({ page }) => {
  await signIn(page);
  const y = () => page.evaluate(() => window.scrollY);
  const down = async () => { await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight)); expect(await y()).toBeGreaterThan(100); };
  await page.setViewportSize({ width: 1000, height: 400 });
  await page.locator('#nav [data-tab="settings"]').click();
  await page.locator('#settingsNav [data-sub="alarm"]').click();
  await down();
  await page.locator('#settingsNav [data-sub="offline"]').dispatchEvent('click');
  expect(await y()).toBe(0);
  await page.locator('#settingsNav [data-sub="alarm"]').click();
  await down();
  await page.locator('#nav [data-tab="incidents"]').click();
  expect(await y()).toBe(0);
  await expect(page.locator('#homeTitle')).toBeInViewport();
});
