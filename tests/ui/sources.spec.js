// The page Monitoring: a card for each source, connecting one in three steps with an address that is shown
// only once, and the way from a source to its rules.
const { test, expect, signIn, checkPage } = require('./fixtures');

const UNSAVED = 'Deine Änderungen sind noch nicht gespeichert und gehen verloren. Trotzdem fortfahren?';
const NOT_COPIED = 'Die Adresse wird nicht noch einmal gezeigt, und du hast sie nicht kopiert. Trotzdem fortfahren?';
const answer = (page, yes) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await (yes ? d.accept() : d.dismiss()); }); };
const listed = async (api) => (await (await api.get('/api/admin/integrations')).json()).integrations;
const add = async (api, name, more = {}) => {
  const r = await api.post('/api/admin/integrations', { data: { name: 'Klicktest ' + name, unmatched: 'ignore', delay_seconds: 0, ...more } });
  expect(r.ok(), await r.text()).toBeTruthy();
  return r.json();
};
const card = (page, name) => page.locator('#integrations .source').filter({ has: page.getByRole('heading', { name: 'Klicktest ' + name, exact: true }) });
async function open(page) {
  await signIn(page);
  await page.goto('/#monitoring');
  await page.reload();
  await expect(page.locator('#ibState')).toHaveText('Läuft');
}
const clear = async (api) => {
  for (const g of await listed(api)) await api.delete('/api/admin/integrations/' + g.id);
  await api.delete('/api/admin/inbound');
  for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
};
test.beforeEach(({ api }) => clear(api));
test.afterEach(({ api }) => clear(api));

test('a source is connected in three steps; its address is there only once', async ({ page, api, request, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page);
  await expect(page.locator('#integrations')).toContainText('Hier steht jede Quelle mit ihrem letzten Eingang.');
  await checkPage(page, request, 'no source yet');
  await expect(page.locator('#tab-monitoring').getByRole('button', { name: 'Quelle verbinden' })).toHaveCount(1); // once is enough
  await page.locator('#sourceNew').click();
  await expect(page.locator('#gSystem')).toBeFocused();
  await expect(page.locator('#gAddressHint')).toHaveText('Die Adresse erscheint hier nach „Anlegen“, nur dieses eine Mal.');

  // The system helps with the name and the guide; a name typed in stays.
  await page.locator('#gSystem').selectOption('checkmk');
  await expect(page.locator('#gName')).toHaveValue('Checkmk');
  await expect(page.locator('#gGuide')).toHaveText('Anleitung für Checkmk');
  await expect(page.locator('#gGuide')).toHaveAttribute('href', 'https://notiflag.de/integrationen/checkmk/');
  await page.locator('#gName').fill('Klicktest Nord');
  await page.locator('#gSystem').selectOption('grafana');
  await expect(page.locator('#gName')).toHaveValue('Klicktest Nord');
  await expect(page.locator('#gGuide')).toHaveAttribute('href', /github\.com\/.*\/integrations\/grafana\/README\.md$/);
  await page.locator('#gDelay').fill('0');
  await page.locator('#gSave').click();

  const url = page.locator('#tokenUrl');
  await expect(url).toHaveText(/^http.*\/api\/hooks\/sb_/);
  await expect(page.locator('#gCopyUrl')).toBeFocused();
  await expect(page.locator('#gSave')).toHaveText('Alles gespeichert');
  await expect(page.locator('#gArrival')).toHaveText('Wartet auf den ersten Eingang');
  await expect(card(page, 'Nord')).toContainText('Wartet auf den ersten Eingang');
  await checkPage(page, request, 'address of a new source');
  expect((await listed(api)).map((g) => [g.name, g.unmatched, g.delay_seconds, g.targets])).toEqual([['Klicktest Nord', 'draft', 0, []]]);

  // Not copied: closing asks, and No keeps the address.
  answer(page, false);
  await page.locator('#gCancel').click();
  expect(page.dialogs).toEqual([NOT_COPIED]);
  const address = await url.textContent();
  await page.locator('#gCopyUrl').click();
  await expect(page.locator('#gCopyUrl')).toHaveText('Kopiert');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(address);

  // The first event shows on its own, in the form and on the card.
  expect((await request.post(new URL(address).pathname, { data: { status: 'ok', host: 'klicktest-x' } })).ok()).toBeTruthy();
  await expect(page.locator('#gArrival')).toHaveText('Verbunden: Der erste Eingang ist da.', { timeout: 12000 });
  await expect(card(page, 'Nord')).toContainText('(1 insgesamt)');
  await expect(url).toHaveText(address);

  // Closed: no question any more, and the address is gone for good.
  await page.locator('#gCancel').click();
  expect(page.dialogs.length).toBe(1);
  await expect(page.locator('#sourceBox')).toBeHidden();
  await expect(card(page, 'Nord').getByRole('button', { name: 'Verbindung' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('#gHeading')).toHaveText('Verbindung: Klicktest Nord');
  await expect(page.locator('#tokenBox')).toBeHidden();
  await expect(url).toBeEmpty();
  await expect(page.locator('#gAddressHint')).toHaveText('Die Adresse wurde nur beim Anlegen gezeigt. Ist sie verloren, verbinde eine neue Quelle.');
});

test('changing and deleting a source, and what others do meanwhile', async ({ page, api, request }) => {
  const a = (await add(api, 'A', { targets: ['team:EDV'], unmatched: 'publish' })).integration;
  const b = (await add(api, 'B')).integration;
  await open(page);
  await expect(card(page, 'A')).toContainText('Ohne Regel: Unverändert veröffentlichen → Benachrichtigungsgruppe: EDV');
  await card(page, 'A').getByRole('button', { name: 'Verbindung' }).click();
  await expect(page.locator('#gName')).toHaveValue('Klicktest A');
  // The system is not stored: choosing one is no change.
  await page.locator('#gSystem').selectOption('prtg');
  await expect(page.locator('#gSave')).toHaveText('Alles gespeichert');
  await expect(page.locator('#gName')).toHaveValue('Klicktest A');

  // While something is typed the page refreshes itself, and the entries stay.
  await page.locator('#gDelay').fill('90');
  expect((await api.put('/api/admin/integrations/' + b.id, { data: { name: 'Klicktest B2' } })).ok()).toBeTruthy();
  await expect(card(page, 'B2')).toHaveCount(1, { timeout: 12000 });
  await expect(page.locator('#gDelay')).toHaveValue('90');
  await expect(page.locator('#gDelay')).toBeFocused();
  answer(page, false);
  await card(page, 'B2').getByRole('button', { name: 'Verbindung' }).click();
  expect(page.dialogs).toEqual([UNSAVED]);
  await expect(page.locator('#gName')).toHaveValue('Klicktest A');
  await page.locator('#gSave').click();
  await expect(page.locator('#integrationMsg')).toHaveText('Gespeichert.');
  await expect(card(page, 'A')).toContainText('Wartet 90 s vor der Anzeige');
  expect((await listed(api)).find((g) => g.id === a.id)).toMatchObject({ name: 'Klicktest A', unmatched: 'publish', delay_seconds: 90, targets: ['team:EDV'] });

  // Deleting names the source, its last event and what follows.
  await page.locator('#gDelete').click();
  expect(page.dialogs.at(-1)).toBe('Quelle „Klicktest A“ löschen?\nVon ihr kam noch nichts an.\n\nIhre Alarme werden dann abgelehnt. Offene Meldungen von ihr beendest du von Hand.');
  expect((await listed(api)).length).toBe(2);
  answer(page, true);
  await page.locator('#gDelete').click();
  await expect(page.locator('#sourcesMsg')).toHaveText('Quelle „Klicktest A“ gelöscht.');
  await expect(card(page, 'A')).toHaveCount(0);
  await expect(page.locator('#sourceBox')).toBeHidden();

  // Deleted by somebody else while being changed: the entries stay and can be connected anew.
  await card(page, 'B2').getByRole('button', { name: 'Verbindung' }).click();
  await page.locator('#gName').fill('Klicktest B3');
  expect((await api.delete('/api/admin/integrations/' + b.id)).ok()).toBeTruthy();
  await expect(page.locator('#integrationMsg')).toHaveText(/^Diese Quelle wurde inzwischen gelöscht/, { timeout: 12000 });
  await checkPage(page, request, 'source deleted meanwhile');
  await page.locator('#gSave').click();
  await expect(page.locator('#tokenUrl')).toContainText('/api/hooks/sb_');
  expect((await listed(api)).map((g) => g.name)).toEqual(['Klicktest B3']);
});

test('from a source to its rules: its folder only, and new rules go into it', async ({ page, api, request }) => {
  await add(api, 'Nord/Süd');
  for (const [pattern, folder] of [['klicktest-a', ''], ['klicktest-b', 'Klicktest Nord - Süd/Netz']])
    expect((await api.post('/api/admin/rules', { data: { pattern, title: pattern, folder, enabled: true, targets: ['team:EDV'] } })).ok()).toBeTruthy();
  await add(api, 'Leer');
  await open(page);
  const names = () => page.locator('#rules .item:not(.folder) code').allTextContents();
  await card(page, 'Nord/Süd').getByRole('button', { name: 'Regeln' }).click();
  await expect(page).toHaveURL(/#rules\/monitoring$/);
  await expect.poll(names).toEqual(['klicktest-b']);
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-b');
  await expect(page.locator('#rulesTools .onlyfolder')).toContainText('Nur Ordner „Klicktest Nord - Süd“');
  await expect(page.locator('#ruleForm')).toContainText('Der Ordner ordnet nur die Liste: Regeln gelten für alle Quellen.');
  await checkPage(page, request, 'rules of a source');

  // A new rule starts in the folder, which is no change yet; another folder shows all rules again.
  await page.locator('#ruleNew').click();
  await expect(page.locator('#rFolder')).toHaveValue('Klicktest Nord - Süd');
  await page.locator('#rFolder').fill('Woanders');
  await page.locator('#rPattern').fill('klicktest-c');
  await page.locator('#rTitle').fill('klicktest-c');
  await page.locator('#ruleForm [data-all]').click();
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toContainText('Gespeichert.');
  await expect.poll(names).toEqual(['klicktest-a', 'klicktest-b', 'klicktest-c']);
  await expect(page.locator('#rulesTools .onlyfolder')).toBeHidden();

  // A source without a folder: all rules, and the folder waits for the first one.
  await page.locator('#nav [data-tab=monitoring]').click();
  await card(page, 'Leer').getByRole('button', { name: 'Regeln' }).click();
  await expect(page.locator('#rulesTools .onlyfolder')).toContainText('Neue Regeln kommen in den Ordner „Klicktest Leer“');
  expect(await names()).toHaveLength(3);
  await page.locator('#ruleNew').click();
  await expect(page.locator('#rFolder')).toHaveValue('Klicktest Leer');
  await page.locator('#rCancel').click();
  await page.locator('#rulesTools').getByRole('button', { name: 'Alle Regeln zeigen' }).click();
  await page.locator('#ruleNew').click();
  await expect(page.locator('#rFolder')).toHaveValue('');
});

test('the log keeps focus and opened entries while new ones come in, and leads to a rule', async ({ page, api, request }) => {
  const { token } = await add(api, 'Zabbix');
  const hook = async (host) => expect((await request.post('/api/hooks/' + token, { data: { status: 'problem', host, title: host } })).ok()).toBeTruthy();
  await hook('klicktest-1');
  await open(page);
  const rows = page.locator('#ibList .entry');
  await rows.locator('.toggle').click();
  await expect(page.locator('#ibList .detail pre')).toContainText('klicktest-1');
  await rows.locator('.toggle').evaluate((el) => { el.dataset.same = '1'; });
  await hook('klicktest-2');
  await expect(rows).toHaveCount(2, { timeout: 5000 });
  await expect(rows.nth(1).locator('.toggle')).toBeFocused();
  await expect(rows.nth(1).locator('.toggle')).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('#ibList .detail')).toHaveCount(1);

  // Half a window: nothing sideways, and the columns do not lie on each other.
  await page.setViewportSize({ width: 960, height: 768 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  const over = await rows.first().locator('td').evaluateAll((cells) => cells.filter((td) => td.scrollWidth > td.clientWidth + 1).length);
  expect(over).toBe(0);
  await checkPage(page, request, 'inbound log in half a window');

  await rows.first().getByRole('button', { name: 'Regel anlegen' }).click();
  await expect(page).toHaveURL(/#rules\/monitoring$/);
  await expect(page.locator('#rPattern')).toHaveValue(/^klicktest-2/);
  await page.locator('#rCancel').click();
});

test('with an add-on: recipients are chosen on purpose, and the message stands at the button', async ({ page, api }) => {
  await page.route('**/api/meta', async (route) => {
    const r = await route.fetch();
    await route.fulfill({ response: r, json: { ...(await r.json()), script: true } });
  });
  await page.route('**/ext.js', (route) => route.fulfill({ contentType: 'text/javascript', body: `
    Notiflag.extend({ kinds: [{ kind: 'customer', label: 'Kunde', options: () => ['nord'], labelFor: (v) => 'Kunde ' + v }] });` }));
  await open(page);
  await page.locator('#sourceNew').click();
  await expect(page.locator('#gTargets option[value=customer]')).toHaveCount(1);
  await page.locator('#gName').fill('Klicktest Hub');
  await page.locator('#gSave').click();
  await expect(page.locator('#integrationMsg')).toHaveClass(/bad/);
  await expect(page.locator('#integrationMsg')).not.toBeEmpty();
  expect(await listed(api)).toEqual([]);
  await page.locator('#gTargets select').selectOption('local');
  await page.locator('#gSave').click();
  await expect(page.locator('#tokenUrl')).toContainText('/api/hooks/sb_');
  await expect(card(page, 'Hub')).toContainText('→ Nur Rechner direkt an diesem Hub');
  expect((await listed(api)).map((g) => g.targets)).toEqual([[]]);
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});
