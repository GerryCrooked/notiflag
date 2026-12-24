// A message by hand (step 8 of the new web UI): nobody is chosen at the start, the button to send says what
// is missing, only "everyone" is asked about, and the search finds every kind of recipient.
const { test, expect, signIn, checkPage } = require('./fixtures');

const clear = async (api) => { for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id); };
const active = async (api, title) => (await (await api.get('/api/admin/incidents')).json()).incidents.find((i) => i.title === title);
const tile = (page, name) => page.locator('#iTiles').getByRole('button', { name, exact: true });

test.describe('a message by hand', () => {
  const teams = [];
  test.beforeEach(async ({ api }) => {
    await clear(api);
    for (let n = 1; n <= 9; n += 1) {
      const r = await api.post('/api/admin/teams', { data: { name: `Klicktest ${n}`, targets: [`host:PC-K${n}-*`] } });
      expect(r.ok(), await r.text()).toBeTruthy();
      const d = await r.json(); teams.push(d.id || (d.team && d.team.id));
    }
  });
  test.afterEach(async ({ api }) => {
    await clear(api);
    for (const x of (await (await api.get('/api/admin/teams')).json()).teams) if (x.name.startsWith('Klicktest')) await api.delete('/api/admin/teams/' + x.id);
  });

  test('nobody is chosen by itself; only everyone is asked about', async ({ page, api, request }) => {
    await signIn(page);
    await page.goto('/#incidents');
    await page.locator('#messageNew').click();
    await expect(page).toHaveURL(/#incidents\/new$/);
    await expect(page.locator('#iTitle')).toBeFocused();
    const send = page.locator('#iSend'), why = page.locator('#iWhy');
    await expect(page.locator('#iTiles [aria-pressed="true"]')).toHaveCount(0);
    await expect(page.locator('#iTiles button').first()).toHaveText('Alle');
    expect(await page.locator('#iTiles button').count()).toBeLessThanOrEqual(9); // everyone and at most eight groups
    await expect(send).toHaveAttribute('aria-disabled', 'true');
    await expect(why).toHaveText('Gib zuerst einen Titel ein.');
    await page.locator('#iTitle').fill('Klicktest von Hand');
    await expect(why).toHaveText('Wähle zuerst einen Empfänger.');
    await expect(send).toHaveAccessibleDescription('Wähle zuerst einen Empfänger.');
    await expect(page.locator('#preview')).toContainText('Klicktest von Hand');
    await expect(page.locator('#stageNote')).toHaveText('Niemand sieht es, bevor du sendest.');
    await send.click({ force: true });
    await expect(tile(page, 'Alle')).toBeFocused();
    expect(await active(api, 'Klicktest von Hand')).toBeUndefined();
    await checkPage(page, request, 'message by hand');
    // A group: sent without a question. Everyone and groups exclude each other.
    await tile(page, 'Alle').click();
    await tile(page, 'Klicktest 2').click();
    await expect(tile(page, 'Alle')).toHaveAttribute('aria-pressed', 'false');
    await expect(send).toHaveAttribute('aria-disabled', 'false');
    await expect(why).toHaveText('');
    await page.locator('#iSeverity [data-v="info"]').click();
    await expect(page.locator('#iSeverity [data-v="info"]')).toBeFocused();
    await send.click();
    await expect(page.locator('#homeMsg')).toHaveText('Gesendet.');
    await expect(page.locator('#homeTitle')).toBeFocused();
    await expect(page.locator('#active .item', { hasText: 'Klicktest von Hand' })).toContainText('Klicktest 2');
    expect(await active(api, 'Klicktest von Hand')).toMatchObject({ targets: ['team:Klicktest 2'], severity: 'info' });
    expect(page.dialogs).toEqual([]);
    // Everyone: asked, no keeps the entries, yes sends.
    await page.locator('#messageNew').click();
    await expect(page.locator('#iTitle')).toHaveValue('');
    await expect(page.locator('#iTiles [aria-pressed="true"]')).toHaveCount(0);
    await page.locator('#iTitle').fill('Klicktest an alle');
    await tile(page, 'Alle').click();
    page.removeAllListeners('dialog');
    page.once('dialog', async (d) => { expect(d.message()).toBe('„Klicktest an alle“ an alle Computer senden?'); await d.dismiss(); });
    await send.click();
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest an alle');
    expect(await active(api, 'Klicktest an alle')).toBeUndefined();
    page.once('dialog', (d) => d.accept());
    await send.click();
    await expect(page.locator('#homeMsg')).toHaveText('Gesendet.');
    expect(await active(api, 'Klicktest an alle')).toMatchObject({ targets: [], severity: 'error' });
  });

  test('the search finds every kind; planned, refused and cancelled', async ({ page, api, request }) => {
    await page.route('**/api/admin/targets', async (r) => {
      const known = await (await r.fetch()).json();
      await r.fulfill({ json: { ...known, directory: true, groups: ['CN=Klicktest Lager,OU=Gruppen,DC=firma'], users: ['klicktest.anna'], ous: ['OU=Klicktest Werk,DC=firma'], computers: ['pc-klicktest-01'], entra: { names: {} } } });
    });
    await page.route('**/api/admin/entra/search?*', (r) => r.fulfill({ json: { results: r.request().url().includes('kind=group') ? [{ id: '11111111-2222-3333-4444-555555555555', name: 'Klicktest Wolke', detail: '' }] : [] } }));
    await signIn(page);
    await page.goto('/#incidents/new');
    const search = page.locator('#iSearch'), found = page.locator('#iFound');
    await search.fill('klicktest');
    for (const text of ['Klicktest 9 Benachrichtigungsgruppe', 'Klicktest Lager Gruppe', 'Klicktest Werk OU', 'klicktest.anna Benutzer', 'PC-KLICKTEST-01 Computer', 'Klicktest Wolke Entra-Gruppe']) await expect(found).toContainText(text);
    await checkPage(page, request, 'recipients found');
    await found.getByRole('checkbox', { name: /Klicktest 9/ }).check(); // a group without a tile
    await found.getByRole('checkbox', { name: /Klicktest Wolke/ }).check();
    await search.fill('PC-LAGER-*');
    await search.press('Enter'); // goes to the hits, does not send
    await expect(found.getByRole('checkbox').first()).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.locator('#iTargets .chip')).toHaveCount(3);
    await expect(page.locator('#iTargets .chips')).toContainText('PC-LAGER-*');
    await search.press('Escape');
    await expect(found).toBeHidden();
    // A chip removes a recipient again.
    await page.getByRole('button', { name: /Wolke entfernen/ }).click();
    await expect(page.locator('#iTargets .chip')).toHaveCount(2);
    // Refused by the server: said at the button, the entries stay.
    await page.locator('#iTitle').fill('Klicktest geplant');
    await page.locator('#incidentForm > details summary').click();
    const local = (hours) => { const d = new Date(Date.now() + hours * 3600e3); return new Date(d - d.getTimezoneOffset() * 60e3).toISOString().slice(0, 16); };
    await page.locator('#iStart').fill(local(2));
    await expect(page.locator('#iSend')).toHaveText('Einplanen');
    await expect(page.locator('#iHint')).toContainText(/^Erscheint ab .*\d auf den ausgewählten Bildschirmen\.$/);
    await page.locator('#iEnd').fill(local(1));
    page.expectRefused();
    await page.locator('#iSend').click();
    await expect(page.locator('#incidentMsg')).not.toBeEmpty();
    await expect(page.locator('#iTitle')).toHaveValue('Klicktest geplant');
    await page.locator('#iEnd').fill(local(3));
    await page.locator('#iSend').click();
    await expect(page.locator('#homeMsg')).toHaveText('Eingeplant.');
    await expect(page.locator('#planned .item', { hasText: 'Klicktest geplant' })).toBeVisible();
    expect((await active(api, 'Klicktest geplant')).targets).toEqual(['team:Klicktest 9', 'host:PC-LAGER-*']);
    // What was said about it goes with the next step, and the next form starts folded and with "Senden".
    await page.locator('#planned .item', { hasText: 'Klicktest geplant' }).getByRole('button', { name: 'Absagen' }).click();
    await expect(page.locator('#homeMsg')).toBeEmpty();
    await page.locator('#messageNew').click();
    await expect(page.locator('#iStart')).toBeHidden();
    await expect(page.locator('#iSend')).toHaveText('Senden');
    await expect(page.locator('#iHint')).toContainText('innerhalb einer Sekunde');
    await page.goto('/#incidents');
    // Cancelled: asks, and the form is empty the next time.
    await page.locator('#messageNew').click();
    await page.locator('#iTitle').fill('Doch nicht');
    await page.locator('#iCancel').click();
    await expect(page.locator('#homeTitle')).toBeFocused();
    expect(page.dialogs).toHaveLength(1);
    await page.locator('#messageNew').click();
    await expect(page.locator('#iTitle')).toHaveValue('');
    await page.unrouteAll({ behavior: 'ignoreErrors' });
  });

  test('the button to send stays in reach and covers no field', async ({ page }) => {
    await signIn(page);
    for (const [width, height] of [[1366, 768], [960, 600]]) {
      await page.setViewportSize({ width, height });
      await page.goto('/#incidents/new');
      await page.locator('#iSearch').fill('k');
      await expect(page.locator('#iSend')).toBeInViewport({ ratio: 1 });
      const hits = await page.locator('#iFound').boundingBox(), over = await page.locator('.sendbar').boundingBox();
      expect(hits.y + hits.height, `hits at ${width}`).toBeLessThanOrEqual(over.y + 1);
      await page.locator('#incidentForm > details').evaluate((d) => { d.open = true; });
      for (const id of ['#iTitle', '#iMessage', '#iSearch', '#iStart', '#iEnd']) {
        await page.locator(id).focus();
        await page.locator(id).scrollIntoViewIfNeeded();
        await expect(page.locator('#iSend')).toBeInViewport({ ratio: 1 });
        const field = await page.locator(id).boundingBox(), bar = await page.locator('.sendbar').boundingBox();
        expect(field.y + field.height, `${id} at ${width}`).toBeLessThanOrEqual(bar.y + 1);
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    }
  });
});
