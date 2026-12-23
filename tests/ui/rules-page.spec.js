// The page of the monitoring rules: the list on the left, the chosen rule on the right (order in
// the list, saving, recipients chosen on purpose, two admins, half a window).
const { test, expect, signIn, checkPage } = require('./fixtures');

const sayNo = (page) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await d.dismiss(); }); };
const sayYes = (page) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await d.accept(); }); };
const UNSAVED = 'Deine Änderungen sind noch nicht gespeichert und gehen verloren. Trotzdem fortfahren?';

const listed = async (api) => (await (await api.get('/api/admin/rules')).json()).rules;
const add = async (api, pattern, more = {}) => {
  const r = await api.post('/api/admin/rules', { data: { pattern: 'klicktest-' + pattern, title: 'Klicktest ' + pattern, ...more } });
  expect(r.ok(), await r.text()).toBeTruthy();
  return r.json();
};
const row = (page, pattern) => page.locator('#rules .item:not(.folder)').filter({ has: page.locator('code', { hasText: new RegExp(`^klicktest-${pattern}$`) }) });
async function open(page) {
  await signIn(page);
  await page.goto('/#rules/monitoring');
  await page.reload();
  await expect(page.locator('#ruleForm')).toBeAttached();
}

test('recipients of a rule are chosen on purpose; "everyone" is still stored as an empty list', async ({ page, api, request }) => {
  await add(api, 'alt');
  await add(api, 'edv', { targets: ['team:EDV'] });
  await open(page);
  const chips = page.locator('#rTargets .chip');
  // A rule from before, without recipients: it goes to everyone, stays valid and can be saved.
  await expect(chips).toHaveText(['Alle×']);
  await page.locator('#rMessage').fill('Neu');
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toHaveText('Gespeichert.');
  expect((await listed(api))[0]).toMatchObject({ message: 'Neu', targets: [] });

  // A new one: nobody is chosen, and it cannot be saved like that.
  await page.locator('#ruleNew').click();
  await expect(page.locator('#rPattern')).toBeFocused();
  await expect(chips).toHaveText(['Noch niemand gewählt']);
  await page.locator('#rPattern').fill('klicktest-neu');
  await page.locator('#rTitle').fill('Klicktest neu');
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toHaveText('Wähle zuerst einen Empfänger.');
  expect((await listed(api)).length).toBe(2);
  await checkPage(page, request, 'new rule without recipients');

  // Everyone and single recipients exclude each other.
  const all = page.locator('#rTargets').getByRole('button', { name: 'Alle', exact: true });
  await all.click();
  await expect(chips).toHaveText(['Alle×']);
  await expect(all).toHaveCount(0);
  await page.locator('#rTargets select').selectOption('host');
  await page.locator('#rTargets input[list]').fill('PC-LAGER-*');
  await page.locator('#rTargets input[list]').press('Enter');
  await expect(chips).toHaveText(['Computer-Muster: PC-LAGER-*×']);
  await page.locator('#rTargets .chip button').click();
  await expect(chips).toHaveText(['Noch niemand gewählt']);
  await all.click();
  await page.locator('#rTargets .chip button').click();
  await expect(chips).toHaveText(['Noch niemand gewählt']);
  await all.click();
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toHaveText('Gespeichert.');
  expect((await listed(api))[2]).toMatchObject({ pattern: 'klicktest-neu', targets: [], enabled: true });
  // The new rule is open and chosen in the list.
  await expect(row(page, 'neu').locator('.choose')).toHaveAttribute('aria-pressed', 'true');
});

test('one rule after the other: chosen by keyboard, unsaved changes ask, active, preview, delete', async ({ page, api, request }) => {
  for (const p of ['a', 'b', 'c']) await add(api, p, { severity: 'warning', message: 'Text ' + p });
  await open(page);
  const save = page.locator('#rSave');
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-a');
  await expect(save).toHaveText('Alles gespeichert');
  await expect(page.locator('#rPreview')).toHaveText('Einschränkung: Klicktest a  –  Text a');
  await expect(page.locator('#rulesRest')).toContainText('Alles andere');

  await row(page, 'b').locator('.choose').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-b');
  await expect(row(page, 'b').locator('.choose')).toBeFocused();
  // Up and Down stand at the chosen rule only, and it stays chosen.
  await expect(page.locator('#rules [data-step=down]')).toHaveCount(1);
  await row(page, 'b').getByRole('button', { name: 'Runter' }).click();
  await expect.poll(async () => (await listed(api)).map((r) => r.pattern)).toEqual(['klicktest-a', 'klicktest-c', 'klicktest-b']);
  await expect(row(page, 'b').getByRole('button', { name: 'Runter' })).toBeDisabled();
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-b');

  // Changed: Save and Cancel are offered, and another rule only after a question.
  await page.locator('#rEnabled').uncheck();
  await expect(save).toHaveText('Speichern');
  sayNo(page);
  await row(page, 'a').locator('.choose').click();
  expect(page.dialogs).toEqual([UNSAVED]);
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-b');
  await expect(page.locator('#rEnabled')).not.toBeChecked();
  await save.click();
  await expect(save).toHaveText('Alles gespeichert');
  await expect(row(page, 'b').locator('.chip')).toHaveText(['aus']);
  expect((await listed(api)).map((r) => r.enabled)).toEqual([true, true, false]);
  await checkPage(page, request, 'a rule switched off');

  // What concerns several rules is offered with a filter only.
  await expect(page.getByRole('button', { name: 'Alle angezeigten einschalten' })).toBeHidden();
  await page.locator('#rulesTools .rfilter').fill('klicktest-b');
  await page.getByRole('button', { name: 'Alle angezeigten einschalten' }).click();
  await expect.poll(async () => (await listed(api)).every((r) => r.enabled)).toBe(true);
  // The rule open on the right follows.
  await expect(page.locator('#rEnabled')).toBeChecked();
  await page.locator('#rulesTools .rfilter').fill('');

  // Deleting asks; No keeps it.
  await page.locator('#rDelete').click();
  expect(page.dialogs.at(-1)).toBe('Regel 3 „klicktest-b“ löschen?');
  expect((await listed(api)).length).toBe(3);
  sayYes(page);
  await page.locator('#rDelete').click();
  await expect.poll(async () => (await listed(api)).length).toBe(2);
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-a');
  await page.locator('#rulesIo .undo').click();
  await expect(row(page, 'b')).toHaveCount(1);

  // The last row leads to the integrations, which decide about everything else.
  await page.locator('#rulesRest').click();
  await expect(page).toHaveURL(/#monitoring$/);
});

test('two admins: a rule deleted meanwhile keeps what was written, one changed meanwhile is shown', async ({ page, api }) => {
  const a = await add(api, 'a');
  const b = await add(api, 'b');
  await open(page);
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-a');
  await page.locator('#rTitle').fill('Klicktest von mir');
  expect((await api.delete('/api/admin/rules/' + a.id)).ok()).toBeTruthy();
  page.expectRefused();
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toHaveText('Diese Regel wurde inzwischen gelöscht. Deine Eingaben stehen noch hier: „Anlegen“ speichert sie als neue Regel.');
  await expect(page.locator('#rTitle')).toHaveValue('Klicktest von mir');
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toHaveText('Gespeichert.');
  expect((await listed(api)).map((r) => r.title)).toEqual(['Klicktest b', 'Klicktest von mir']);

  await row(page, 'b').locator('.choose').click();
  await api.put('/api/admin/rules/' + b.id, { data: { pattern: 'klicktest-b', title: 'Klicktest geändert' } });
  await page.locator('#nav [data-tab=monitoring]').click();
  await page.locator('#nav [data-tab=rules]').click();
  await expect(page.locator('#rTitle')).toHaveValue('Klicktest geändert');
});

test('laptop and half a window: always within reach, the list folds away after choosing', async ({ page, api, request }) => {
  for (let n = 10; n < 40; n++) await add(api, 'nr' + n);
  await page.setViewportSize({ width: 1366, height: 768 });
  await open(page);
  // The list scrolls in itself: the rule on the right and the bar with Save stay in sight.
  await row(page, 'nr38').locator('.choose').click();
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-nr38');
  await expect(row(page, 'nr38')).toBeInViewport();
  await expect(page.locator('#rPattern')).toBeInViewport();
  await expect(page.locator('#rSave')).toBeInViewport();

  await page.setViewportSize({ width: 960, height: 768 });
  await page.reload();
  await expect(page.locator('#rules')).toBeVisible();
  await expect(page.locator('#ruleForm')).toBeHidden();
  await row(page, 'nr38').locator('.choose').click();
  await expect(page.locator('#rules')).toBeHidden();
  await expect(page.locator('#rPattern')).toHaveValue('klicktest-nr38');
  await expect(page.locator('#rPattern')).toBeInViewport();
  await expect(page.locator('#rSave')).toBeInViewport();
  await expect(page.locator('#ruleToList')).toBeFocused();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  await checkPage(page, request, 'a rule in half a window');
  await page.locator('#ruleToList').click();
  await expect(row(page, 'nr38').locator('.choose')).toBeFocused();
  await expect(row(page, 'nr38')).toBeInViewport();
  // A new rule given up leads back to the list.
  await page.locator('#ruleNew').click();
  await expect(page.locator('#rPattern')).toBeFocused();
  await page.locator('#rCancel').click();
  await expect(page.locator('#rules')).toBeVisible();
});

test('with an add-on: its recipients, and "only this hub" is chosen on purpose too', async ({ page, api }) => {
  await add(api, 'alt');
  await page.route('**/api/meta', async (route) => {
    const r = await route.fetch();
    await route.fulfill({ response: r, json: { ...(await r.json()), script: true } });
  });
  await page.route('**/ext.js', (route) => route.fulfill({ contentType: 'text/javascript', body: `
    Notiflag.extend({ kinds: [{ kind: 'customer', label: 'Kunde', options: () => ['nord'], labelFor: (v) => 'Kunde ' + v }] });` }));
  await open(page);
  const chips = page.locator('#rTargets .chip');
  await expect(chips).toHaveText(['Nur Rechner direkt an diesem Hub×']);
  await expect(page.locator('#rSave')).toHaveText('Alles gespeichert');
  await page.locator('#ruleNew').click();
  await expect(chips).toHaveText(['Noch niemand gewählt']);
  await page.locator('#rTargets select').selectOption('customer');
  await page.locator('#rTargets input[list]').fill('nord');
  await page.locator('#rTargets input[list]').press('Enter');
  await expect(chips).toHaveText(['Kunde nord×']);
  // Chosen and taken away again: nobody, not "only this hub".
  await page.locator('#rTargets .chip button').click();
  await page.locator('#rTargets select').selectOption('local');
  await expect(chips).toHaveText(['Nur Rechner direkt an diesem Hub']);
  await page.locator('#rPattern').fill('klicktest-hub');
  await page.locator('#rTitle').fill('Klicktest Hub');
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toHaveText('Gespeichert.');
  expect((await listed(api))[1]).toMatchObject({ pattern: 'klicktest-hub', targets: [] });
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});
