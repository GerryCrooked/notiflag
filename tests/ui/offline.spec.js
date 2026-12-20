// Settings → Bar → "Server not reachable" (0.13): off by default, fields greyed out until the box
// is ticked, the attempts hint with the client's waiting times, a preview, cross-check targets,
// saving and loading, and what desktops get in display.offline.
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
  await page.goto('/#settings/bar');
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Server nicht erreichbar' })).toBeVisible();
  const box = page.getByLabel('Meldung anzeigen, wenn der Server nicht erreichbar ist');
  await expect(box).not.toBeChecked();
  for (const id of ['#sOfflineValue', '#sOfflineUnit', '#sOfflineSeverity', '#sOfflineTitle', '#sOfflineMessage', '#sOfflineAdminTitle']) {
    await expect(page.locator(id)).toBeDisabled();
  }
  await expect(page.locator('#sOfflineChecks input').first()).toBeDisabled();

  await box.check();
  await expect(page.locator('#sOfflineTitle')).toBeEnabled();
  await expect(page.locator('#sOfflineValue')).toHaveValue('3');
  // Preview with the standard texts of the server language.
  const preview = page.locator('#sOfflinePreview');
  await expect(preview).toHaveClass(/warning/);
  await expect(preview).toHaveText(/^Eingeschränkt: Netzwerkstörung\s+–\s+Die Verbindung zum Statusserver ist unterbrochen\./);
  // Attempts: the hint shows the time with the waiting times of the client (5 + 10 + 15 + 20 s;
  // for 20: 5 + … + 60 = 390 s, then 7 × 60 s = 810 s).
  const hint = page.locator('#sOfflineAttempts');
  await expect(hint).toBeHidden();
  await page.locator('#sOfflineUnit').selectOption('attempts');
  await page.locator('#sOfflineValue').fill('5');
  await expect(hint).toContainText('5 Versuche ≈ 50 Sekunden');
  await page.locator('#sOfflineValue').fill('20');
  await expect(hint).toContainText('20 Versuche ≈ etwa 14 Minuten');
  await page.locator('#sOfflineValue').fill('5');
  // Own texts with {since}; the preview fills in the time.
  await page.locator('#sOfflineSeverity').selectOption('error');
  await page.locator('#sOfflineTitle').fill('Netz weg');
  await page.locator('#sOfflineMessage').fill('Seit {since} keine Verbindung. Bitte nicht anrufen.');
  await expect(preview).toHaveClass(/error/);
  await expect(preview).toHaveText(/^Störung: Netz weg\s+–\s+Seit \d\d:\d\d keine Verbindung\./);
  // Cross-check targets: a name is optional.
  const rows = page.locator('#sOfflineChecks .checkrow');
  await expect(rows).toHaveCount(5);
  await rows.nth(0).locator('input').nth(0).fill('Domain-Controller');
  await rows.nth(0).locator('input').nth(1).fill('DC01.firma.local:445');
  await rows.nth(1).locator('input').nth(1).fill('https://www.example.com');
  // A target that is neither host:port nor a web address is refused.
  await rows.nth(2).locator('input').nth(1).fill('nur-ein-name');
  const msg = page.locator('#offlineMsg');
  page.expectRefused();
  await page.locator('[data-msg="offlineMsg"]').click();
  await expect(msg).toHaveText('Ein Prüfziel muss Host:Port oder eine Webadresse mit http:// oder https:// sein');
  await rows.nth(2).locator('input').nth(1).fill('');
  await page.locator('[data-msg="offlineMsg"]').click();
  await expect(msg).toHaveText('Gespeichert.');
  await checkPage(page, request, 'offline settings');

  // Saved as entered, normalised by the server.
  const s = await settings();
  expect([s.offline_enabled, s.offline_after_value, s.offline_after_unit, s.offline_severity, s.offline_title])
    .toEqual([true, 5, 'attempts', 'error', 'Netz weg']);
  expect(s.offline_checks).toEqual([
    { name: 'Domain-Controller', target: 'dc01.firma.local:445' },
    { name: 'https://www.example.com', target: 'https://www.example.com' },
  ]);
  expect(s.offline_admin_recipients).toEqual(['host:ADM-*']);
  // Desktops: everything they need while the server is away; admin texts only for admins.
  const desk = await state('PC-01');
  expect(desk).toMatchObject({ enabled: true, after_value: 5, after_unit: 'attempts', severity: 'error', title: 'Netz weg', admin: false, admin_title: '' });
  expect(desk.checks).toHaveLength(2);
  const admin = await state('ADM-07');
  expect(admin).toMatchObject({ admin: true, admin_title: 'Notiflag-Server nicht erreichbar' });
  expect(admin.admin_message).toContain('{since}');

  // Loaded again after a reload.
  await page.reload();
  await expect(box).toBeChecked();
  await expect(page.locator('#sOfflineUnit')).toHaveValue('attempts');
  await expect(page.locator('#sOfflineValue')).toHaveValue('5');
  await expect(page.locator('#sOfflineTitle')).toHaveValue('Netz weg');
  await expect(rows.nth(0).locator('input').nth(1)).toHaveValue('dc01.firma.local:445');
  await expect(hint).toContainText('5 Versuche');

  // Switched off: fields greyed out again, desktops get it off, the rest is kept.
  await box.uncheck();
  await expect(page.locator('#sOfflineTitle')).toBeDisabled();
  await page.locator('[data-msg="offlineMsg"]').click();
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
