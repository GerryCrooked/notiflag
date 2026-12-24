// Changing a message that is on screen or planned, templates, and using a message that is over again: nothing
// typed is lost without a question, and recipients that are gone never turn into everyone.
const { test, expect, signIn, checkPage } = require('./fixtures');

const all = async (api, path, key) => (await (await api.get('/api/admin/' + path)).json())[key];
const message = async (api, title) => (await all(api, 'incidents', 'incidents')).find((i) => i.title === title);
const send = async (api, data) => { const r = await api.post('/api/admin/incidents', { data }); expect(r.ok(), await r.text()).toBeTruthy(); return r.json(); };
const pill = (page, name) => page.locator('#iTpls').getByRole('button', { name, exact: true });
const tile = (page, name) => page.locator('#iTiles button', { has: page.locator('span', { hasText: new RegExp(`^${name}$`) }) });
const clear = async (api) => {
  for (const i of await all(api, 'incidents', 'incidents')) await api.delete('/api/admin/incidents/' + i.id);
  for (const x of await all(api, 'templates', 'templates')) await api.delete('/api/admin/templates/' + x.id);
  for (const x of await all(api, 'teams', 'teams')) if (x.name.startsWith('Klicktest')) await api.delete('/api/admin/teams/' + x.id);
};

test.describe('changing, templates, using again', () => {
  test.beforeEach(async ({ api }) => {
    await clear(api);
    for (const n of [1, 2]) expect((await api.post('/api/admin/teams', { data: { name: `Klicktest ${n}`, targets: [`host:PC-K${n}-*`] } })).ok()).toBeTruthy();
  });
  test.afterEach(async ({ api }) => clear(api));

  test('a message on screen gets another text; a message begun is still there afterwards', async ({ page, api, request }) => {
    const { id } = await send(api, { title: 'Klicktest Mail', message: 'alt', severity: 'error', targets: ['team:Klicktest 1'] });
    await signIn(page);
    await page.goto('/#incidents/new');
    await page.locator('#iTitle').fill('Klicktest angefangen');
    await tile(page, 'Klicktest 2').click();
    await page.goto('/#incidents');
    const item = page.locator('#active .item', { hasText: 'Klicktest Mail' });
    await item.getByRole('button', { name: 'Ändern' }).click();
    await expect(page.locator('#iHeading')).toHaveText('Meldung ändern');
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest Mail');
    await expect(page.locator('#iFixedTo')).toHaveText('Benachrichtigungsgruppe: Klicktest 1');
    for (const hidden of ['#iWhoBox', '#iTplBox', '#iStart', '#iNameBox']) await expect(page.locator(hidden)).toBeHidden();
    await expect(page.locator('#iSend')).toHaveAttribute('aria-disabled', 'true');
    await expect(page.locator('#iWhy')).toHaveText('Noch nichts geändert.');
    await checkPage(page, request, 'change a message');
    await page.locator('#iTitle').fill('Klicktest Mail ab 15 Uhr');
    await page.locator('#iSeverity [data-v="warning"]').click();
    await expect(page.locator('#preview')).toContainText('Klicktest Mail ab 15 Uhr');
    await page.locator('#iSend').click();
    await expect(page.locator('#homeMsg')).toHaveText('Geändert.');
    await expect(page.locator('#active .item', { hasText: 'Klicktest Mail ab 15 Uhr' })).toContainText(/geändert .* von /);
    expect(await message(api, 'Klicktest Mail ab 15 Uhr')).toMatchObject({ id, message: 'alt', severity: 'warning', targets: ['team:Klicktest 1'], version: 1 });
    // The message begun before is back, with its recipient.
    await page.locator('#messageNew').click();
    await expect(page.locator('#iHeading')).toHaveText('Von Hand melden');
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest angefangen');
    await expect(tile(page, 'Klicktest 2')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#iSend')).toHaveText('Senden');
    expect(page.dialogs).toEqual([]);
  });

  test('two admins at once: the second one sees what it says now', async ({ page, api, request }) => {
    const { id } = await send(api, { title: 'Klicktest Netz', message: 'alt', targets: ['team:Klicktest 1'] });
    const put = (data) => api.put('/api/admin/incidents/' + id, { data });
    await signIn(page);
    await page.locator('#active .item', { hasText: 'Klicktest Netz' }).getByRole('button', { name: 'Ändern' }).click();
    await page.locator('#iMessage').fill('Klicktest mein Text');
    expect((await put({ title: 'Klicktest Netz geht wieder', version: 0 })).ok()).toBeTruthy();
    expect((await put({ title: 'Klicktest zu spät', version: 0 })).status()).toBe(409);
    page.expectRefused();
    await page.locator('#iSend').click();
    await expect(page.locator('#iConflict')).toContainText('Störung: Klicktest Netz geht wieder');
    await expect(page.locator('#iConflict')).toContainText('API hat diese Meldung inzwischen geändert.');
    await expect(page.locator('#iMessage')).toHaveValue('Klicktest mein Text');
    await checkPage(page, request, 'changed by somebody else');
    await page.getByRole('button', { name: 'Diesen Stand übernehmen' }).click();
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest Netz geht wieder');
    await expect(page.locator('#iConflict')).toBeHidden();
    await expect(page.locator('#iSend')).toHaveAttribute('aria-disabled', 'true');
    await page.locator('#iMessage').fill('Klicktest neu');
    await page.locator('#iSend').click();
    await expect(page.locator('#homeMsg')).toHaveText('Geändert.');
    expect(await message(api, 'Klicktest Netz geht wieder')).toMatchObject({ message: 'Klicktest neu', version: 2 });
    // Over while it is being changed: said, and nothing comes back.
    await page.locator('#active .item').getByRole('button', { name: 'Ändern' }).click();
    await page.locator('#iTitle').fill('Klicktest nie');
    await api.post(`/api/admin/incidents/${id}/resolve`);
    page.expectRefused();
    await page.locator('#iSend').click();
    await expect(page.locator('#incidentMsg')).toHaveText('Diese Meldung ist beendet oder existiert nicht');
    expect(await message(api, 'Klicktest nie')).toBeUndefined();
  });

  test('planned: the start moves; alarms cannot be changed', async ({ page, api }) => {
    const at = Math.floor(Date.now() / 1000) + 7200;
    await send(api, { title: 'Klicktest Wartung', severity: 'info', starts_at: at, ends_at: at + 7200 });
    await signIn(page);
    await page.locator('#planned .item').getByRole('button', { name: 'Ändern' }).click();
    await expect(page.locator('#iFixedTo')).toHaveText('Alle');
    const d = new Date((at + 3600) * 1000), local = new Date(d - d.getTimezoneOffset() * 60e3).toISOString().slice(0, 16);
    await page.locator('#iStart').fill(local);
    await page.locator('#iSend').click();
    await expect(page.locator('#homeMsg')).toHaveText('Geändert.');
    const now = await message(api, 'Klicktest Wartung');
    expect(now.starts_at).toBe(Math.floor((at + 3600) / 60) * 60);
    expect(now.ends_at, 'to the second, it was not touched').toBe(at + 7200);
    expect((await api.put('/api/admin/incidents/' + now.id, { data: { targets: ['team:Klicktest 1'] } })).status()).toBe(400);
  });

  test('templates: written, ordered, used; somebody typed is asked', async ({ page, api, request }) => {
    await signIn(page);
    await page.goto('/#incidents/new');
    await page.locator('#iTplManage').click();
    await expect(page.locator('#tplTitle')).toBeFocused();
    await expect(page.locator('#tplList')).toHaveText('Hier stehen deine Vorlagen.');
    await page.locator('#tplExamples').click();
    await expect(page.locator('#tplMsg')).toHaveText('Beispiele hinzugefügt.');
    await expect(page.locator('#tplList strong')).toHaveText(['E-Mail', 'Internet', 'Telefon', 'Drucker', 'Wartung']);
    await page.locator('#tplExamples').click();
    await expect(page.locator('#tplMsg')).toHaveText('Alle Beispiele sind schon da.');
    await checkPage(page, request, 'templates');
    // One of one's own, with fixed recipients.
    await page.locator('#tplNew').click();
    await expect(page.locator('#iName')).toBeFocused();
    await expect(page.locator('#iWhy')).toHaveText('Gib der Vorlage zuerst einen Namen.');
    await page.locator('#iName').fill('Klicktest Kasse');
    await page.locator('#iTitle').fill('Klicktest Kasse steht');
    await expect(page.locator('#iWhy')).toHaveText('Ohne Empfänger wählst du sie beim Senden.');
    await tile(page, 'Klicktest 1').click();
    await checkPage(page, request, 'new template');
    await page.locator('#iSend').click();
    await expect(page.locator('#tplMsg')).toHaveText('Gespeichert.');
    const row = page.locator('#tplList .item', { hasText: 'Klicktest Kasse' }), up = row.getByRole('button', { name: /^Hoch/ });
    await expect(row.getByRole('button', { name: /^Ändern/ })).toBeFocused();
    await up.focus();
    for (let n = 4; n >= 0; n -= 1) {
      await page.keyboard.press('Enter');
      await expect(page.locator('#tplList strong').nth(n)).toHaveText('Klicktest Kasse');
      await expect(up).toBeFocused();
    }
    // A name twice is refused, the entries stay.
    await page.locator('#tplNew').click();
    await page.locator('#iName').fill('drucker');
    await page.locator('#iTitle').fill('Klicktest');
    page.expectRefused();
    await page.locator('#iSend').click();
    await expect(page.locator('#incidentMsg')).toHaveText('Eine Vorlage mit diesem Namen gibt es schon');
    await expect(page.locator('#iName')).toHaveValue('drucker');
    await page.locator('#iCancel').click();
    await page.locator('#tplDone').click();
    // Used: fills in, sends nothing. Nothing typed, so nothing is asked, also not for the next one.
    const asked = page.dialogs.length;
    await pill(page, 'Klicktest Kasse').click();
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest Kasse steht');
    await expect(pill(page, 'Klicktest Kasse')).toHaveAttribute('aria-pressed', 'true');
    await expect(tile(page, 'Klicktest 1')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#iSend')).toHaveAttribute('aria-disabled', 'false');
    await pill(page, 'Drucker').click();
    await expect(page.locator('#iTitle')).toHaveValue('Drucken geht nur eingeschränkt');
    await expect(page.locator('#iTiles [aria-pressed="true"]')).toHaveCount(0); // still to be chosen, not everyone
    await expect(page.locator('#iWhy')).toHaveText('Wähle zuerst einen Empfänger.');
    expect(page.dialogs).toHaveLength(asked);
    // Typed: asked, and no keeps it.
    await page.locator('#iMessage').fill('Klicktest getippt');
    page.removeAllListeners('dialog');
    page.once('dialog', async (d) => { expect(d.message()).toBe('Deine Eingaben durch die Vorlage „E-Mail“ ersetzen?'); await d.dismiss(); });
    await pill(page, 'E-Mail').click();
    await expect(page.locator('#iMessage')).toHaveValue('Klicktest getippt');
    page.once('dialog', (d) => d.accept());
    await pill(page, 'E-Mail').click();
    await expect(page.locator('#iTitle')).toHaveValue('E-Mail ist gestört');
    expect(await all(api, 'incidents', 'incidents')).toEqual([]);
    // The group follows its new name, and cannot be deleted while a template names it.
    const team = (await all(api, 'teams', 'teams')).find((x) => x.name === 'Klicktest 1');
    expect((await api.put('/api/admin/teams/' + team.id, { data: { name: 'Klicktest Neu', targets: team.targets } })).ok()).toBeTruthy();
    expect((await all(api, 'templates', 'templates'))[0].targets).toEqual(['team:Klicktest Neu']);
    const kept = await api.delete('/api/admin/teams/' + team.id);
    expect(kept.status()).toBe(409);
    expect(await kept.text()).toContain('Klicktest Kasse');
    await page.goto('/#deploy/groups');
    await page.locator('#teams .team', { hasText: 'Klicktest Neu' }).click();
    page.on('dialog', (d) => d.accept());
    await page.locator('#tPlaces .place', { hasText: 'Klicktest Kasse' }).click();
    await expect(page.locator('#iName')).toHaveValue('Klicktest Kasse');
  });

  test('more than eight templates: the others are in a list', async ({ page, api, request }) => {
    for (let n = 1; n <= 10; n += 1) expect((await api.post('/api/admin/templates', { data: { name: `Klicktest V${n}`, title: `Klicktest Titel ${n}`, recipients: n === 10 ? 'all' : 'choose' } })).ok()).toBeTruthy();
    await page.setViewportSize({ width: 960, height: 700 });
    await signIn(page);
    await page.goto('/#incidents/new');
    await expect(page.locator('#iTpls button')).toHaveCount(8);
    await page.locator('#iTplMore').selectOption({ label: 'Klicktest V10' });
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest Titel 10');
    await expect(tile(page, 'Alle')).toHaveAttribute('aria-pressed', 'true');
    expect(page.dialogs).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(960);
    await checkPage(page, request, 'many templates');
  });

  test('used again: without the times, and nobody left is nobody chosen', async ({ page, api, request }) => {
    const over = async (data) => { const { id } = await send(api, data); await api.post(`/api/admin/incidents/${id}/resolve`); };
    const at = Math.floor(Date.now() / 1000) + 7200;
    await over({ title: 'Klicktest beide', message: 'Text', severity: 'info', targets: ['team:Klicktest 1', 'team:Klicktest 2'], ends_at: at });
    await over({ title: 'Klicktest einer', targets: ['team:Klicktest 1'] });
    await over({ title: 'Klicktest alle' });
    const one = (await all(api, 'teams', 'teams')).find((x) => x.name === 'Klicktest 1');
    expect((await api.delete('/api/admin/teams/' + one.id)).ok()).toBeTruthy();
    await signIn(page);
    const again = async (title) => { await page.goto('/#incidents'); await page.locator('#history .item', { hasText: title }).getByRole('button', { name: 'Erneut verwenden' }).click(); };
    await again('Klicktest beide');
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest beide');
    await expect(page.locator('#iSeverity .on')).toHaveText('Hinweis');
    await expect(page.locator('#iEnd')).toHaveValue('');
    await expect(page.locator('#iGone')).toHaveText('Nicht mehr vorhanden: Benachrichtigungsgruppe: Klicktest 1.');
    await expect(page.locator('#iTargets .chip')).toHaveCount(1);
    await checkPage(page, request, 'used again');
    await again('Klicktest einer');
    await expect(page.locator('#iGone')).toContainText('Wähle neu, wer es sehen soll.');
    await expect(page.locator('#iTiles [aria-pressed="true"]')).toHaveCount(0);
    await expect(page.locator('#iSend')).toHaveAttribute('aria-disabled', 'true');
    await again('Klicktest alle');
    await expect(page.locator('#iGone')).toBeHidden();
    await expect(tile(page, 'Alle')).toHaveAttribute('aria-pressed', 'true');
    expect(page.dialogs).toEqual([]);
  });
});
