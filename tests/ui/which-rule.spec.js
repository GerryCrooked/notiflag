// "Which rule applies?" for monitoring (0.12, B3): an event typed in or taken from the inbound log,
// evaluated by the server like a real alert. Nothing is stored or sent.
const { test, expect, signIn, checkPage } = require('./fixtures');

test('which rule applies: typed in and from the inbound log, nothing stored', async ({ page, api, request }) => {
  expect((await api.delete('/api/admin/inbound')).ok()).toBeTruthy();
  for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
  const held = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Prüfung Checkmk', unmatched: 'draft', delay_seconds: 0 } })).json();
  const slow = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Prüfung Zabbix', unmatched: 'publish', delay_seconds: 90 } })).json();
  await api.post('/api/admin/rules', { data: { pattern: 'klicktest-mail*/*', title: 'E-Mail auf {host} gestört', message: '{message}', severity: 'error', targets: ['team:EDV'] } });
  const incidents = async () => (await (await api.get('/api/admin/incidents')).json()).incidents.length;
  try {
    await signIn(page);
    await page.goto('/#rules/monitoring');
    await page.reload();
    const result = page.locator('#mcResult');

    // Typed in: the rule, its recipients, the bar with the placeholders filled, the waiting time.
    await page.locator('#mcIntegration').selectOption({ label: 'Klicktest Prüfung Zabbix' });
    await page.locator('#mcHost').fill('klicktest-mail01');
    await page.locator('#mcService').fill('SMTP');
    await page.locator('#mcMore summary').click();
    await page.locator('#mcMessage').fill('Port 25 antwortet nicht');
    await page.locator('#mcSeverity').selectOption('warning');
    await page.locator('#mcCheck').click();
    await expect(result.locator('> strong')).toHaveText('Regel 1 „klicktest-mail*/*“ greift: Die Meldung würde ohne Freigabe veröffentlicht.');
    await expect(result).toContainText('Empfänger: Benachrichtigungsgruppe: EDV');
    await expect(result.locator('.bar')).toHaveText('Störung: E-Mail auf klicktest-mail01 gestört  –  Port 25 antwortet nicht');
    await expect(result.locator('.bar')).toHaveClass(/error/);
    await expect(result).toContainText('Angezeigt nach 90 s, falls es sich bis dahin nicht erholt hat.');
    await expect(result.locator('ol li')).toHaveText(['Problem gemeldet (Schlüssel klicktest-mail01/SMTP)',
      'Regel 1 „klicktest-mail*/*“ passt (verglichen mit: Host/Dienst).', 'Wird nach 90 s Wartezeit angezeigt.']);
    await checkPage(page, request, 'which rule applies, typed in');

    // No rule: the setting of the integration decides; the bar once approved.
    await page.locator('#mcIntegration').selectOption({ label: 'Klicktest Prüfung Checkmk' });
    await page.locator('#mcHost').fill('klicktest-db5');
    await page.locator('#mcService').fill('');
    await page.locator('#mcTitle').fill('Datenbank antwortet nicht');
    await page.locator('#mcTitle').press('Enter');
    await expect(result.locator('> strong')).toHaveText('Keine Regel greift: Die Meldung würde zur Freigabe vorgehalten.');
    await expect(result).toContainText('Die Leiste nach der Freigabe:');
    await expect(result.locator('.bar')).toHaveText('Einschränkung: Datenbank antwortet nicht  –  Port 25 antwortet nicht');

    // Nothing to evaluate: said beside the button.
    for (const id of ['#mcHost', '#mcTitle']) await page.locator(id).fill('');
    page.expectRefused();
    await page.locator('#mcCheck').click();
    await expect(page.locator('#mcMsg')).toHaveText('Gib einen Host, einen Dienst oder einen Titel an.');
    await expect(result).toBeEmpty();
    expect(await incidents()).toBe(0);

    // From the inbound log: the fields filled as received, with the integration it came from.
    expect((await request.post('/api/hooks/' + held.token, { data: { status: 'DOWN', host: 'klicktest-nas1', service: 'RAID', title: 'RAID beeinträchtigt', message: 'Platte 3 fehlt', severity: 'info' } })).ok()).toBeTruthy();
    await page.locator('#nav [data-tab="monitoring"]').click();
    const entry = page.locator('#inbound .entry.draft');
    await entry.locator('.toggle').click();
    await page.locator('#inbound .entry.draft + .detail').getByRole('button', { name: 'Welche Regel greift?' }).click();
    await expect(page).toHaveURL(/#rules\/monitoring$/);
    await expect(page.locator('#mcIntegration')).toHaveValue(held.integration.id);
    await expect(page.locator('#mcHost')).toHaveValue('klicktest-nas1');
    await expect(page.locator('#mcService')).toHaveValue('RAID');
    await expect(page.locator('#mcTitle')).toHaveValue('RAID beeinträchtigt');
    await expect(page.locator('#mcMessage')).toHaveValue('Platte 3 fehlt');
    await expect(page.locator('#mcSeverity')).toHaveValue('info');
    // A message is open for it: that comes first, what the rules decide only once it is resolved.
    await expect(result.locator('> .warn')).toHaveText('Zu diesem Alarm ist gerade eine Meldung offen: Ein echter Alarm zählte jetzt nur als Wiederholung.');
    await expect(result.locator('> .line').first()).toHaveText('Sobald die Meldung behoben ist: Keine Regel greift: Die Meldung würde zur Freigabe vorgehalten.');
    await expect(result.locator('> strong')).toHaveCount(0);
    await checkPage(page, request, 'which rule applies, from the inbound log');
    // Only the alert that came in made a message; the checks made none.
    expect(await incidents()).toBe(1);
  } finally {
    for (const r of (await (await api.get('/api/admin/rules')).json()).rules) await api.delete('/api/admin/rules/' + r.id);
    for (const i of [held, slow]) await api.delete('/api/admin/integrations/' + i.integration.id);
    for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
  }
});
