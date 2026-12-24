// The settings (step 6 of the new web UI): six pages, each saves only what was changed on it, one bar at
// the bottom, mistakes at their field, and the search over everything. What a page holds in depth is
// tested elsewhere: offline.spec.js, backup.spec.js, provider.spec.js.
const { test, expect, signIn, checkPage } = require('./fixtures');

const settingsOf = async (api) => (await api.get('/api/admin/settings')).json();
const put = async (api, data) => expect((await api.put('/api/admin/settings', { data })).ok()).toBeTruthy();
const nav = (page, sub) => page.locator(`#settingsNav [data-sub="${sub}"]`);
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const WAV = Buffer.concat([Buffer.from('RIFF'), Buffer.from([44, 0, 0, 0]), Buffer.from('WAVEfmt '), Buffer.from([16, 0, 0, 0, 1, 0, 1, 0, 0x40, 0x1f, 0, 0, 0x40, 0x1f, 0, 0, 1, 0, 8, 0]), Buffer.from('data'), Buffer.from([8, 0, 0, 0, 128, 128, 128, 128, 128, 128, 128, 128])]);
// What the page sends to the settings.
const sent = (page) => {
  const list = [];
  page.on('request', (r) => { if (r.method() === 'PUT' && r.url().endsWith('/api/admin/settings')) list.push(r.postDataJSON()); });
  return list;
};

test.describe('settings', () => {
  let before;
  test.beforeEach(async ({ api, page }) => {
    before = await settingsOf(api);
    await signIn(page);
  });
  test.afterEach(async ({ api }) => {
    await put(api, before);
    await api.delete('/api/admin/logo');
    await api.delete('/api/admin/sounds/info');
  });

  test('one bar counts the changes of its page, saves only those, or drops them', async ({ page, api, request }) => {
    const puts = sent(page);
    await page.goto('/#settings/bar');
    const bar = page.locator('#settingsBar'), count = page.locator('#setCount'), msg = page.locator('#settingsMsg');
    await expect(page.locator('#sHeight')).toHaveValue(String(before.height_px));
    await expect(page.locator('#sound-info')).toBeVisible();
    await expect(bar).toBeHidden();
    await page.locator('#sHeight').fill('60');
    await expect(count).toHaveText('1 Änderung nicht gespeichert');
    await page.locator('#sound-info').selectOption('SystemAsterisk');
    await expect(count).toHaveText('2 Änderungen nicht gespeichert');
    // Back to what it was is no change.
    await page.locator('#sound-info').selectOption('');
    await expect(count).toHaveText('1 Änderung nicht gespeichert');
    await page.locator('#sound-info').selectOption('SystemAsterisk');
    // Another page has its own bar; the list tells where changes wait.
    await nav(page, 'look').click();
    await expect(bar).toBeHidden();
    await expect(nav(page, 'bar')).toContainText('2 Änderungen nicht gespeichert');
    await page.locator('#sSubtitle').fill('Klicktest Untertitel');
    await checkPage(page, request, 'changes on two pages');
    // Meanwhile somebody else changes another field of the first page.
    await put(api, { resolved_seconds: 77 });
    await page.locator('#setSave').click();
    await expect(msg).toHaveText('Gespeichert.');
    await expect(page.locator('#setSave')).toBeHidden();
    expect(puts).toEqual([{ subtitle: 'Klicktest Untertitel' }]);
    await expect(page.locator('#brandSub')).toHaveText('Klicktest Untertitel');
    await nav(page, 'bar').click();
    await expect(page.locator('#sHeight')).toHaveValue('60');
    await expect(page.locator('#sound-info')).toHaveValue('SystemAsterisk');
    await page.locator('#setSave').click();
    await expect(msg).toHaveText('Gespeichert.');
    expect(puts[1]).toEqual({ height_px: 60, sound_info: 'SystemAsterisk' });
    expect(await settingsOf(api)).toMatchObject({ height_px: 60, sound_info: 'SystemAsterisk', resolved_seconds: 77, subtitle: 'Klicktest Untertitel' });
    await expect(page.locator('#sResolved')).toHaveValue('77');
    // Dropped: as it was, the bar is gone, the focus is not lost.
    await page.locator('#sHeight').fill('99');
    await page.locator('#setDiscard').click();
    await expect(page.locator('#sHeight')).toHaveValue('60');
    await expect(page.locator('#sHeight')).toBeFocused();
    await expect(bar).toBeHidden();
    // The confirmation goes away on its own.
    await page.locator('#sHeight').fill('61');
    await page.locator('#sHeight').press('Enter');
    await expect(msg).toHaveText('Gespeichert.');
    await expect(page.locator('#sHeight')).toBeFocused();
    await expect(bar).toBeHidden({ timeout: 10_000 });
    expect(page.dialogs).toEqual([]);
  });

  test('mistakes stand at their field, also in a folded part', async ({ page, api, request }) => {
    const puts = sent(page);
    await page.goto('/#settings/bar');
    await expect(page.locator('#sHeight')).toHaveValue(String(before.height_px));
    await page.locator('.setpage:visible .rare summary').click();
    await page.locator('#sInitialSeconds').fill('');
    await page.locator('#sInitialHeight').fill('9999');
    await page.locator('.setpage:visible .rare summary').click();
    await expect(page.locator('#sInitialHeight')).toBeHidden();
    await page.locator('#setSave').click();
    await expect(page.locator('#sInitialHeight')).toBeFocused();
    await expect(page.locator('#sInitialHeight')).toBeInViewport();
    await expect(page.locator('#sInitialHeight')).toHaveAttribute('aria-invalid', 'true');
    await expect(page.locator('#sInitialHeight')).toHaveAccessibleDescription('Gib eine ganze Zahl von 24 bis 300 ein.');
    await expect(page.locator('#sInitialSecondsErr')).toHaveText('Gib eine ganze Zahl von 0 bis 60 ein.');
    await expect(page.locator('#settingsMsg')).toHaveText('Nicht gespeichert: Bitte prüf die markierten Eingaben.');
    await checkPage(page, request, 'mistakes', { english: false });
    expect(puts).toEqual([]);
    await page.locator('#sInitialHeight').fill('100');
    await expect(page.locator('#sInitialHeightErr')).toBeHidden();
    await expect(page.locator('#sInitialHeight')).not.toHaveAttribute('aria-invalid');
    await page.locator('#setDiscard').click();
    await expect(page.locator('#sInitialSecondsErr')).toBeHidden();
    // Empty name; and a key combination only the server can judge.
    await nav(page, 'look').click();
    await page.locator('#sName').fill('  ');
    await page.locator('#setSave').click();
    await expect(page.locator('#sNameErr')).toHaveText('Dieses Feld darf nicht leer sein.');
    await page.locator('#setDiscard').click();
    await nav(page, 'alarm').click();
    await page.locator('#sAlarmHotkey').fill('Ctrl+C');
    page.expectRefused();
    await page.locator('#setSave').click();
    await expect(page.locator('#sAlarmHotkeyErr')).toHaveText(/^Tastenkombination/);
    await expect(page.locator('#sAlarmHotkey')).toBeFocused();
    await expect(page.locator('#sAlarmHotkey')).toHaveValue('Ctrl+C');
    await expect(page.locator('#setCount')).toHaveText('1 Änderung nicht gespeichert');
    expect((await settingsOf(api)).alarm_hotkey).toBe(before.alarm_hotkey);
    await page.locator('#setDiscard').click();
  });

  test('Enter saves its own page only, and nothing outside its form', async ({ page, api }) => {
    const puts = sent(page);
    await page.goto('/#settings/bar');
    await expect(page.locator('#sHeight')).toHaveValue(String(before.height_px));
    await page.locator('#sHeight').fill('70');
    await nav(page, 'look').click();
    // Nothing changed here: Enter does nothing.
    await page.locator('#sName').press('Enter');
    await page.locator('#sSubtitle').fill('Enter');
    // Fields for something that takes effect at once do not save the page.
    await page.locator('.setpage:visible .rare summary').click();
    await page.locator('#langCode').press('Enter');
    await expect(page.locator('#setCount')).toHaveText('1 Änderung nicht gespeichert');
    expect(puts).toEqual([]);
    await page.locator('#sSubtitle').press('Enter');
    await expect(page.locator('#settingsMsg')).toHaveText('Gespeichert.');
    expect(puts).toEqual([{ subtitle: 'Enter' }]);
    expect((await settingsOf(api)).height_px).toBe(before.height_px);
    await nav(page, 'alarm').click();
    await page.locator('#sAlarmDouble').click();
    await page.locator('#sTestComputer').press('Enter');
    await expect(page.locator('#testMsg')).toHaveText('Computer eingeben.');
    expect(puts.length).toBe(1);
  });

  test('what takes effect at once keeps the entries', async ({ page, api }) => {
    await page.goto('/#settings/look');
    await expect(page.locator('#sName')).toHaveValue(before.name);
    // Logo: chosen, saved with the bar, removed at once.
    await expect(page.locator('#logoRemove')).toBeHidden();
    await page.locator('#sLogo').setInputFiles({ name: 'logo.png', mimeType: 'image/png', buffer: PNG });
    await expect(page.locator('#setCount')).toHaveText('1 Änderung nicht gespeichert');
    await page.locator('#setSave').click();
    await expect(page.locator('#settingsMsg')).toHaveText('Gespeichert.');
    await expect(page.locator('#logo')).toHaveJSProperty('hidden', false);
    await page.locator('#sSubtitle').fill('Offen');
    await page.locator('#logoRemove').click();
    await expect(page.locator('#logoRemove')).toBeHidden();
    await expect(page.locator('#sSubtitle')).toHaveValue('Offen');
    // A file the server refuses: said at the field.
    await page.locator('#sLogo').setInputFiles({ name: 'logo.png', mimeType: 'image/png', buffer: Buffer.from('kein Bild') });
    page.expectRefused();
    await page.locator('#setSave').click();
    await expect(page.locator('#sLogoErr')).not.toBeEmpty();
    await expect(page.locator('#sSubtitle')).toHaveValue('Offen');
    await page.locator('#sLogo').setInputFiles([]);
    // A language file: the new language can be chosen, the entry is still there.
    await page.locator('.setpage:visible .rare summary').click();
    await page.locator('#langFile').setInputFiles({ name: 'sv.json', mimeType: 'application/json', buffer: Buffer.from('{"_meta":{"code":"sv","name":"Svenska"},"save":"Spara"}') });
    await page.locator('#langUpload').click();
    await expect(page.locator('#langMsg')).toContainText('sv');
    await expect(page.locator('#sLanguage option[value="sv"]')).toHaveCount(1);
    await expect(page.locator('#sLanguage')).toHaveValue('de');
    await expect(page.locator('#sSubtitle')).toHaveValue('Offen');
    expect((await api.delete('/api/admin/locales/sv')).ok()).toBeTruthy();
    // A sound of one's own; removing it keeps the choice made for another kind.
    await nav(page, 'bar').click();
    await page.locator('#sound-info').selectOption('custom');
    await page.locator('#soundFile-info').setInputFiles({ name: 'ton.wav', mimeType: 'audio/wav', buffer: WAV });
    await expect(page.locator('#setCount')).toHaveText('2 Änderungen nicht gespeichert');
    await page.locator('#setSave').click();
    await expect(page.locator('#settingsMsg')).toHaveText('Gespeichert.');
    await expect(page.locator('#sSounds').getByRole('button', { name: 'Anhören' })).toBeVisible();
    await page.locator('#sound-error').selectOption('SystemHand');
    await page.locator('#sSounds').getByRole('button', { name: 'Datei entfernen' }).click();
    await expect(page.locator('#sSounds').getByRole('button', { name: 'Anhören' })).toHaveCount(0);
    await expect(page.locator('#sound-error')).toHaveValue('SystemHand');
    await expect(page.locator('#sound-info')).toHaveValue('custom');
    await expect(page.locator('#setCount')).toHaveText('1 Änderung nicht gespeichert');
    // The drill.
    await nav(page, 'alarm').click();
    await page.locator('#sAlarmDouble').click();
    await page.locator('#sTestModeOn').click();
    await expect(page.locator('#sTestModeOff')).toBeVisible();
    await page.locator('#sTestModeOff').click();
    await expect(page.locator('#sTestModeOn')).toBeVisible();
    await expect(page.locator('#setCount')).toHaveText('1 Änderung nicht gespeichert');
  });

  test('the search finds a setting, opens its page and points at it', async ({ page, request }) => {
    await page.goto('/#settings/look');
    await expect(page.locator('#sound-info')).toBeAttached();
    const search = page.locator('#setSearch'), hits = page.locator('#setHits .hit');
    await search.fill('ton');
    await expect(hits.first()).toContainText('Töne: ');
    expect(await hits.count()).toBeGreaterThanOrEqual(5);
    await expect(page.locator('#sName')).toBeHidden();
    await checkPage(page, request, 'search');
    await search.fill('quatsch mit sosse');
    await expect(page.locator('#setFoundTitle')).toHaveText('Dazu gibt es keine Einstellung.');
    await search.press('Escape');
    await expect(page.locator('#sName')).toBeVisible();
    // Folded away: opened, marked and focused.
    await search.fill('vollbild');
    await hits.filter({ hasText: 'Über Vollbildfenstern' }).click();
    await expect(page).toHaveURL(/#settings\/bar$/);
    await expect(page.locator('#sFullscreen')).toBeFocused();
    await expect(page.locator('#sFullscreen')).toBeInViewport();
    await expect(page.locator('.set.flashed')).toHaveCount(1);
    await expect(search).toHaveValue('');
    // By Enter; a cause not on screen is chosen. What is not on this server is not found.
    await search.fill('dns');
    await search.press('Enter');
    await expect(page).toHaveURL(/#settings\/offline$/);
    await expect(page.locator('[data-cause-box="dns"]')).toBeVisible();
    await search.fill('dienstleister');
    await expect(hits).toHaveCount(0);
    // Changing the page ends the search.
    await nav(page, 'backup').click();
    await expect(search).toHaveValue('');
    await expect(page.locator('#bkDownload')).toBeVisible();
  });

  // Only with Entra ID switched on: this server has none, so the answers are prepared.
  test('Entra ID: recipients in use, their members, test of the connection', async ({ page, request }) => {
    const target = 'entra-group:11111111-2222-3333-4444-555555555555';
    await page.route('**/api/admin/entra', (r) => r.fulfill({ json: { enabled: true, last_sync: 1790000000, stale: false, last_error: null, targets: [{ target, members: 2 }] } }));
    await page.route('**/api/admin/targets', async (r) => {
      const known = await (await r.fetch()).json();
      await r.fulfill({ json: { ...known, entra: { names: { [target]: { name: 'EDV Kasse' } } } } });
    });
    await page.route('**/api/admin/entra/members?*', (r) => r.fulfill({ json: { members: [{ name: 'Kasse Eins', upn: 'kasse1@firma.test', computers: ['PC-KASSE-01'] }, { name: 'Kasse Zwei', upn: 'kasse2@firma.test', computers: [] }], more: false } }));
    await page.route('**/api/admin/entra/test', (r) => r.fulfill({ json: { ok: true, steps: [] } }));
    await page.goto('/#settings/links');
    await page.reload();
    const box = page.locator('#sEntraBox');
    await expect(box).toBeVisible();
    await expect(page.locator('#sEntraTargets')).toContainText('EDV Kasse');
    await page.locator('#sEntraTargets button').click();
    await expect(page.locator('#sEntraMembers')).toContainText('PC-KASSE-01');
    await expect(page.locator('#sEntraMembers')).toContainText('Kasse Zwei');
    await page.locator('#sEntraTest').click();
    await expect(page.locator('#sEntraMsg')).toHaveText('Anmeldung und Rechte sind in Ordnung.');
    await expect(page.locator('#sEntraTest')).toBeFocused();
    await expect(page.locator('#settingsBar')).toBeHidden();
    await checkPage(page, request, 'Entra ID', { english: false });
    // Now the search knows it as well.
    await page.locator('#setSearch').fill('entra');
    await page.locator('#setHits .hit').filter({ hasText: 'Entra ID' }).first().click();
    await expect(page.locator('#sEntraTargets button')).toBeFocused();
    // The list is loaded again after the test of the connection: whoever is in it by then stays there,
    // with the same rows and with changed ones.
    for (const members of [2, 3]) {
      let answer;
      const asked = new Promise((resolve) => {
        page.route('**/api/admin/entra', async (r) => {
          await new Promise((go) => { answer = go; resolve(); });
          await r.fulfill({ json: { enabled: true, last_sync: 1790000000 + members, stale: false, last_error: null, targets: [{ target, members }] } });
        }, { times: 1 });
      });
      await page.locator('#sEntraTest').click();
      await asked;
      await page.locator('#sEntraTargets button').focus();
      const loaded = page.waitForResponse('**/api/admin/entra');
      answer();
      await loaded;
      await expect(page.locator('#sEntraTargets')).toContainText(`${members} Mitglieder`);
      await page.evaluate(() => new Promise((done) => setTimeout(done, 100)));
      await expect(page.locator('#sEntraTargets button')).toBeFocused();
    }
  });

  // The same decision as in the client (cause in client/src/offline.rs).
  test('which causes the targets can tell apart', async ({ page, api }) => {
    await put(api, { offline_enabled: true, offline_checks: [], offline_off: [], offline_admin_recipients: ['team:EDV'] });
    await page.goto('/#settings/offline');
    await page.reload();
    const tip = page.locator('#sOfflineTip'), rows = page.locator('#sOfflineChecks .checkrow'), add = page.locator('#sOfflineAdd');
    const note = (c) => page.locator(`#sOfflineCauses [data-cause="${c}"] small`);
    const target = (n) => rows.nth(n).locator('input').nth(1);
    await expect(tip).toHaveText('Noch nicht erkennbar: Namensauflösung (DNS), Lokales Netzwerk, Internet, Nur der Notiflag-Server.');
    await expect(note('no_network')).toHaveText('Alle betroffenen Computer');
    await expect(note('unknown')).toHaveText('Alle betroffenen Computer');
    await expect(note('server_only')).toHaveText('Braucht mindestens ein Ziel');
    await add.click();
    await target(0).fill('dc01.firma.local'); // not a target yet
    await expect(note('local_network')).toHaveText('Braucht ein lokales Ziel');
    await target(0).fill('dc01.firma.local:445');
    await expect(tip).toHaveText('Noch nicht erkennbar: Namensauflösung (DNS), Internet.');
    await expect(note('unknown')).toHaveText('Kommt nicht vor, weil Ziele eingetragen sind');
    await expect(note('server_only')).toHaveText('Nur Benachrichtigungsgruppe: EDV');
    await add.click();
    await expect(rows.nth(1).locator('select')).toHaveValue('external');
    await target(1).fill('https://www.example.com');
    await expect(tip).toHaveText('Noch nicht erkennbar: Namensauflösung (DNS).');
    await expect(note('dns')).toHaveText('Braucht ein Ziel mit IP-Adresse und eins mit Namen');
    for (const address of ['8.8.8.8:443', 'https://10.0.0.1/status', '[2001:db8::1]:443']) {
      await target(1).fill(address);
      await expect(tip).toHaveText('Damit sind alle Ursachen erkennbar.');
    }
    await page.getByRole('button', { name: 'Ziel 1 entfernen' }).click();
    await expect(target(0)).toBeFocused();
    await expect(tip).toHaveText('Noch nicht erkennbar: Namensauflösung (DNS), Lokales Netzwerk.');
    await page.locator('#setSave').click();
    await expect(page.locator('#settingsMsg')).toHaveText('Gespeichert.');
    expect((await settingsOf(api)).offline_checks).toEqual([{ name: '[2001:db8::1]:443', target: '[2001:db8::1]:443', scope: 'external' }]);
    // A group leads here from the page of the groups.
    await page.goto('/#deploy/groups');
    await page.locator('#teams .team', { hasText: 'EDV' }).click();
    await page.locator('#tPlaces .place', { hasText: 'Admin-Empfänger' }).click();
    await expect(page).toHaveURL(/#settings\/offline$/);
    await expect(page.locator('#sOfflineAdmins')).toBeInViewport();
  });
});
