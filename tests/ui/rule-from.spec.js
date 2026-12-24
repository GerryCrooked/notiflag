// "Make a rule from it" (0.12, B2): the rule form filled from the inbound log or from a message
// waiting for approval, with the trial on the latest events. Nothing is saved before the click.
const { test, expect, signIn, checkPage } = require('./fixtures');

test('make a rule from an inbound log entry and from a waiting message', async ({ page, api, request }) => {
  expect((await api.delete('/api/admin/inbound')).ok()).toBeTruthy();
  const quiet = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Kuma', unmatched: 'ignore', delay_seconds: 0 } })).json();
  const held = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Checkmk', unmatched: 'draft', delay_seconds: 0 } })).json();
  const first = (await (await api.post('/api/admin/rules', { data: { pattern: 'klicktest-mail*/*', title: 'E-Mail ist gestört', targets: [] } })).json()).rules[0];
  const hook = async (token, data) => expect((await request.post('/api/hooks/' + token, { data })).ok()).toBeTruthy();
  const rules = async () => (await (await api.get('/api/admin/rules')).json()).rules;
  try {
    await hook(quiet.token, { status: 'DOWN', host: 'klicktest-drucker3', service: 'Toner', title: 'Toner fast leer', severity: 'warning' });
    await signIn(page);
    await page.goto('/#monitoring');
    await page.reload();
    const dropped = page.locator('#inbound .entry.dropped');
    await dropped.locator('.toggle').click();
    await page.locator('#inbound .entry.dropped + .detail').getByRole('button', { name: 'Regel daraus machen' }).click();

    // The rules have their own page. The form is filled with the most precise pattern; the trial on the inbound log beside it.
    const form = page.locator('#ruleForm');
    await expect(form.locator('#rFromWhat')).toHaveText('Vorschlag aus einem Ereignis von Klicktest Kuma: klicktest-drucker3 / Toner – Toner fast leer. Gespeichert wird erst, wenn du die Regel anlegst.');
    await expect(form.getByLabel('genau diesen Dienst auf diesem Host')).toBeChecked();
    await expect(form.getByLabel('genau diesen Dienst auf diesem Host')).toBeFocused();
    await expect(form.locator('#rPattern')).toHaveValue('klicktest-drucker3/Toner');
    await expect(form.locator('#rTitle')).toHaveValue('Toner fast leer');
    await expect(form.locator('#rMessage')).toHaveValue('{message}');
    await expect(form.locator('#rSeverity')).toHaveValue('warning');
    await expect(form.locator('#rTrial')).toHaveText('Hätte auf 1 von 1 Ereignis im Eingangsprotokoll gepasst.');
    await checkPage(page, request, 'rule form from an inbound log entry');

    // With host, service and title: four ways, the title one too.
    await expect(form.locator('input[name=rScope]')).toHaveCount(4);
    await form.getByLabel('Ereignisse mit diesem Titel').check();
    await expect(form.locator('#rPattern')).toHaveValue('Toner fast leer');
    await expect(form.locator('#rTitle')).toHaveValue('Toner fast leer');

    // Another scope: pattern and proposed title follow; a title of one's own stays.
    await form.getByLabel('diesen Dienst auf allen Hosts').check();
    await expect(form.locator('#rPattern')).toHaveValue('*/Toner');
    await expect(form.locator('#rTitle')).toHaveValue('{title}');
    await form.locator('#rTitle').fill('Toner wechseln');
    await form.getByLabel('alle Dienste dieses Hosts').check();
    await expect(form.locator('#rPattern')).toHaveValue('klicktest-drucker3/*');
    await expect(form.locator('#rTitle')).toHaveValue('Toner wechseln');
    expect((await rules()).length).toBe(1);

    // The trial counts what a rule further up takes first (the first fitting rule wins).
    await hook(quiet.token, { status: 'DOWN', host: 'klicktest-mail01', service: 'Toner', title: 'Toner fast leer' });
    await form.getByLabel('diesen Dienst auf allen Hosts').check();
    await expect(form.locator('#rTrial')).toHaveText('Hätte auf 2 der letzten 2 Ereignisse im Eingangsprotokoll gepasst. 1 davon fängt schon eine Regel weiter oben ab (die erste passende Regel gewinnt).');
    await form.locator('#rPattern').fill('klicktest-nirgends/*');
    await expect(form.locator('#rTrial')).toHaveText('Hätte auf 0 der letzten 2 Ereignisse im Eingangsprotokoll gepasst.');
    await form.locator('#rPattern').fill('*/Toner');
    await expect(form.locator('#rTrial')).toContainText('Hätte auf 2 der letzten 2');

    // Saved only with the click; then the new rule is open.
    // The recipients are not part of the proposal: nobody is chosen, and that is said.
    await page.locator('#rSave').click();
    await expect(page.locator('#ruleMsg')).toHaveText('Wähle zuerst einen Empfänger.');
    expect((await rules()).length).toBe(1);
    await form.locator('#rTargets [data-all]').click();
    await expect(page.locator('#rSave')).toHaveText('Anlegen');
    await page.locator('#rSave').click();
    await expect(page.locator('#ruleMsg')).toHaveText('Gespeichert.');
    const saved = (await rules())[1];
    expect([saved.pattern, saved.title, saved.message, saved.severity]).toEqual(['*/Toner', 'Toner wechseln', '{message}', 'warning']);
    await expect(form.locator('#rFrom')).toBeHidden();
    await expect(form.locator('#rPattern')).toHaveValue('*/Toner');
    await expect(page.locator('#rSave')).toHaveText('Alles gespeichert');

    // Changing a rule shows the trial too, at its own place in the list.
    await page.locator(`#rules [data-rule="${first.id}"]`).locator('.choose').click();
    await expect(form.locator('#rTrial')).toHaveText('Hätte auf 1 der letzten 2 Ereignisse im Eingangsprotokoll gepasst.');

    // From a message waiting for approval: the same proposal; cancelling leaves nothing behind.
    await hook(held.token, { status: 'DOWN', host: 'klicktest-nas1', service: 'RAID', title: 'RAID beeinträchtigt', severity: 'error' });
    await page.goto('/#incidents');
    const draft = page.locator('#tab-incidents .item.draft', { hasText: 'RAID beeinträchtigt' });
    await expect(draft.locator('.acts button')).toHaveText(['Veröffentlichen', 'Anpassen…', 'Regel daraus machen', 'Verwerfen']);
    await draft.getByRole('button', { name: 'Regel daraus machen' }).click();
    await expect(page).toHaveURL(/#rules\/monitoring$/);
    await expect(form.locator('#rFromWhat')).toHaveText('Vorschlag aus einem Ereignis von Klicktest Checkmk: klicktest-nas1 / RAID – RAID beeinträchtigt. Gespeichert wird erst, wenn du die Regel anlegst.');
    await expect(form.locator('#rPattern')).toHaveValue('klicktest-nas1/RAID');
    await expect(form.locator('#rSeverity')).toHaveValue('error');
    await checkPage(page, request, 'rule form from a waiting message');
    await page.locator('#rCancel').click();
    await expect(form.locator('#rFrom')).toBeHidden();
    await expect(form.locator('#rPattern')).toHaveValue('klicktest-mail*/*');
    expect((await rules()).length).toBe(2);
  } finally {
    for (const r of await rules()) await api.delete('/api/admin/rules/' + r.id);
    for (const i of [quiet, held]) await api.delete('/api/admin/integrations/' + i.integration.id);
    for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
  }
});
