// The inbound log of the monitoring sources (0.12, B1): what came in and what became of it.
const { test, expect, signIn, checkPage } = require('./fixtures');

test('inbound log: a dropped alert is there within seconds, as text, with how it was decided', async ({ page, api, request }) => {
  expect((await api.delete('/api/admin/inbound')).ok()).toBeTruthy();
  const quiet = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Kuma', unmatched: 'ignore', delay_seconds: 0 } })).json();
  const loud = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Zabbix', unmatched: 'publish', delay_seconds: 0 } })).json();
  const rule = (await (await api.post('/api/admin/rules', { data: { pattern: 'klicktest-mail*/*', title: 'E-Mail ist gestört', targets: [] } })).json()).rules[0];
  const hook = async (token, data) => expect((await request.post('/api/hooks/' + token, { data })).ok()).toBeTruthy();
  try {
    await signIn(page);
    await page.goto('/#monitoring');
    await page.reload();
    const log = page.locator('#inbound');
    const entries = log.locator('.iblist .entry');
    await expect(log.locator('#ibState')).toHaveText('Läuft');
    await expect(log.locator('#ibEmpty')).toHaveText('Noch nichts empfangen.');
    await expect(log.locator('#ibHint')).toHaveText('Was die Quellen gesendet haben und was daraus wurde. Einträge bleiben 7 Tage, höchstens 5000; nur Administratoren sehen sie.');

    // Without a rule, dropped: in the open log within a few seconds, without reloading. Received
    // content is text, never HTML.
    const sent = Date.now();
    await hook(quiet.token, { status: 'DOWN', host: 'klicktest-drucker3', title: '<img src=x onerror="window.pwned=1">Toner fast leer', token: 'geheim-123' });
    const dropped = log.locator('.entry.dropped');
    await expect(dropped).toContainText('Keine Regel, verworfen', { timeout: 5000 });
    expect(Date.now() - sent).toBeLessThan(5000);
    await expect(dropped).toContainText('klicktest-drucker3 – <img src=x onerror="window.pwned=1">Toner fast leer');
    await expect(dropped).toContainText('Klicktest Kuma');
    expect(await page.evaluate(() => window.pwned)).toBeUndefined();
    await expect(dropped.locator('img')).toHaveCount(0);

    // Opened: the steps of the decision and the received data, without the secret.
    const opened = log.locator('.detail');
    await dropped.locator('.toggle').click();
    await expect(dropped.locator('.toggle')).toHaveAttribute('aria-expanded', 'true');
    await expect(opened.locator('ol li')).toHaveText(['Problem gemeldet (Schlüssel klicktest-drucker3/)',
      'Die einzige Regel passt nicht.', 'Eingestellt für Alarme ohne passende Regel: Ignorieren']);
    await expect(opened.locator('pre')).toContainText('"host": "klicktest-drucker3"');
    await expect(opened.locator('pre')).toContainText('"token": "[removed]"');
    await expect(opened.locator('pre')).not.toContainText('geheim-123');
    await checkPage(page, request, 'inbound log with a dropped alert');

    // The same again: counted on the entry, which stays open.
    await hook(quiet.token, { status: 'DOWN', host: 'klicktest-drucker3', title: '<img src=x onerror="window.pwned=1">Toner fast leer' });
    await expect(dropped.locator('.chip').last()).toContainText('2-mal, zuerst ', { timeout: 5000 });
    await expect(entries).toHaveCount(1);
    await expect(opened.locator('ol')).toBeVisible();

    // A rule that applies: named, with a way to it.
    await hook(loud.token, { status: 'CRIT', host: 'klicktest-mail01', service: 'SMTP', title: 'SMTP' });
    const applied = log.locator('.entry.rule');
    await expect(applied).toContainText('Regel hat gegriffen, veröffentlicht', { timeout: 5000 });
    await expect(applied.locator('[data-act=rule]')).toHaveText('1. E-Mail ist gestört');
    await applied.locator('.toggle').click();
    await expect(log.locator('.detail').first().locator('ol li').nth(1)).toHaveText('Regel 1 „klicktest-mail*/*“ passt (verglichen mit: Host/Dienst).');
    await log.locator('.detail').first().getByRole('button', { name: 'Regel 1 zeigen' }).click();
    await expect(page.locator(`#rules [data-rule="${rule.id}"]`)).toHaveClass(/flash/);
    // The rules have their own page: the way leads there, and the rule is open.
    await expect(page).toHaveURL(/#rules\/monitoring$/);
    await expect(page.locator('#rPattern')).toHaveValue('klicktest-mail*/*');
    await page.locator('#nav [data-tab=monitoring]').click();

    // Filters: only dropped, by source, by text; paused, nothing new comes in.
    await log.getByLabel('Nur verworfene').check();
    await expect(entries).toHaveCount(1);
    await expect(entries.first()).toHaveClass(/dropped/);
    await log.getByLabel('Nur verworfene').uncheck();
    await log.locator('#ibIntegration').selectOption({ label: 'Klicktest Zabbix' });
    await expect(entries).toHaveCount(1);
    await expect(entries.first()).toHaveClass(/rule/);
    await log.locator('#ibIntegration').selectOption({ label: 'Alle Quellen' });
    await log.locator('#ibText').fill('drucker');
    await expect(entries).toHaveCount(1);
    await log.locator('#ibText').fill('');
    await expect(entries).toHaveCount(2);
    await log.getByRole('button', { name: 'Anhalten' }).click();
    await expect(log.locator('#ibState')).toHaveText('Angehalten');
    await hook(quiet.token, { status: 'DOWN', host: 'klicktest-scanner1' });
    await page.waitForTimeout(3000);
    await expect(entries).toHaveCount(2);
    await log.getByRole('button', { name: 'Fortsetzen' }).click();
    await expect(entries).toHaveCount(3);
    await checkPage(page, request, 'inbound log, three entries');

    // Keeping entries: switched off, nothing new is kept; emptied on request.
    await log.locator('summary', { hasText: 'Aufbewahrung' }).click();
    await log.locator('#ibDays').fill('0');
    await log.getByRole('button', { name: 'Speichern' }).click();
    await expect(log.locator('#ibMsg')).toHaveText('Gespeichert.');
    expect(page.dialogs.at(-1)).toBe('Mit 0 Tagen wird nichts mehr protokolliert, und alle Einträge werden gelöscht. Fortfahren?');
    await hook(quiet.token, { status: 'DOWN', host: 'klicktest-off' });
    await page.waitForTimeout(2500);
    await expect(entries).toHaveCount(3);
    await log.getByRole('button', { name: 'Protokoll leeren' }).click();
    expect(page.dialogs.at(-1)).toBe('Alle Einträge des Eingangsprotokolls löschen?');
    // With 0 days the server deletes the entries itself, once a minute: it may have come first.
    await expect(log.locator('#ibMsg')).toHaveText(/^[03] Einträge gelöscht\.$/);
    await expect(log.locator('#ibEmpty')).toHaveText('Das Eingangsprotokoll ist abgeschaltet.');
    await checkPage(page, request, 'inbound log switched off');
  } finally {
    const s = await (await api.get('/api/admin/settings')).json();
    await api.put('/api/admin/settings', { data: { ...s, inbound_log_days: 7 } });
    for (const i of [quiet, loud]) await api.delete('/api/admin/integrations/' + i.integration.id);
    for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
  }
});
