// A message by hand (step 8 of the new web UI): nobody is chosen at the start, the button to send says what
// is missing, only "everyone" is asked about, and the search finds every kind of recipient.
const { test, expect, signIn, checkPage } = require('./fixtures');

const clear = async (api) => { for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id); };
const active = async (api, title) => (await (await api.get('/api/admin/incidents')).json()).incidents.find((i) => i.title === title);
// A tile has the name and, below it, how many desks it reaches.
const tile = (page, name) => page.locator('#iTiles button', { has: page.locator('span', { hasText: new RegExp(`^${name}$`) }) });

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
    await expect(page.locator('#iTiles button span').first()).toHaveText('Alle');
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
    await expect(why).toHaveText('Gerade ist niemand davon verbunden.'); // no reason not to send
    await expect(send).toHaveText('Senden');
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

  const desk = (request, user, computer) => request.get(`/api/client/state?user=${user}&computer=${computer}`, { headers: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT } });

  test('how many desks it goes to, and on how many it arrived', async ({ page, api, request }) => {
    const seats = () => Promise.all([['anna', 'PC-K1-1'], ['anna', 'TS-KLICK'], ['ben', 'TS-KLICK'], ['cem', 'PC-K2-1']].map(([u, c]) => desk(request, u, c)));
    await seats();
    await signIn(page);
    await page.goto('/#incidents/new');
    await page.locator('#iTitle').fill('Klicktest gezählt');
    const send = page.locator('#iSend'), hit = (name) => page.locator('#iFound .hit', { hasText: name });
    await expect(tile(page, 'Klicktest 1').locator('small')).toHaveText('1 Arbeitsplatz');
    await expect(tile(page, 'Klicktest 3').locator('small')).toHaveText('0 Arbeitsplätze');
    await tile(page, 'Klicktest 1').click();
    await expect(send).toHaveText('An 1 Arbeitsplatz senden');
    // Nobody counts twice: the pattern is the same computer again, the terminal server has two users.
    await page.locator('#iSearch').fill('PC-K1-*');
    await expect(hit('PC-K1-*').locator('[data-count]')).toHaveText('1 Arbeitsplatz');
    await hit('PC-K1-*').getByRole('checkbox').check();
    await page.locator('#iSearch').fill('ts-klick');
    await hit('TS-KLICK').getByRole('checkbox').check();
    await expect(send).toHaveText('An 3 Arbeitsplätze senden');
    await expect(page.locator('#iWhy')).toHaveText('');
    // What fits no computer known is said where it is chosen; it can be chosen all the same.
    await page.locator('#iSearch').fill('PC-KLICKTEST-99');
    await expect(hit('PC-KLICKTEST-99')).toContainText('nicht bekannt');
    await page.locator('#iSearch').fill('PC-KLIKTEST-*');
    await expect(hit('PC-KLIKTEST-*')).toContainText('passt zurzeit auf keinen Computer');
    await checkPage(page, request, 'how many desks');
    await page.locator('#iSearch').fill('');
    await page.locator('#incidentForm > details summary').click();
    const d = new Date(Date.now() + 7200e3);
    await page.locator('#iStart').fill(new Date(d - d.getTimezoneOffset() * 60e3).toISOString().slice(0, 16));
    await expect(send).toHaveText('Für 3 Arbeitsplätze einplanen');
    await page.locator('#iStart').fill('');
    await send.click();
    const item = page.locator('#active .item', { hasText: 'Klicktest gezählt' });
    await expect(item).toContainText('an 0 Arbeitsplätzen angekommen');
    await seats(); await seats();
    await expect(item).toContainText('an 3 Arbeitsplätzen angekommen', { timeout: 10000 });
    await item.getByRole('button', { name: 'Als behoben markieren' }).click();
    await expect(page.locator('#history .item', { hasText: 'Klicktest gezählt' })).toContainText('an 3 Arbeitsplätzen angekommen');
  });

  test('stars are the tiles, for every admin; a group that is gone cannot be chosen', async ({ page, api, request }) => {
    let entra = false;
    await page.route('**/api/admin/targets', async (r) => {
      const known = await (await r.fetch()).json();
      if (entra) known.favourites.push({ target: 'group:CN=Klicktest Alt,DC=firma', found: false });
      await r.fulfill({ json: known });
    });
    await signIn(page);
    await page.goto('/#incidents/new');
    const search = page.locator('#iSearch'), star = (name) => page.locator('#iFound').getByRole('button', { name: `${name} als Kachel zeigen` });
    await expect(tile(page, 'Klicktest 1')).toBeVisible(); // without stars: the first groups
    await search.fill('klicktest');
    await star('Klicktest 9').focus();
    await page.keyboard.press('Enter');
    await expect(star('Klicktest 9')).toHaveAttribute('aria-pressed', 'true');
    await expect(star('Klicktest 9')).toBeFocused();
    await expect(page.locator('#iTiles button')).toHaveCount(2);
    await expect(page.locator('#iStars')).toHaveText('Sterne erscheinen beim Senden als Kacheln. 1 von 8 vergeben.');
    await expect(page.locator('#iTiles [aria-pressed="true"]')).toHaveCount(0); // a star chooses nobody
    for (let n = 1; n <= 7; n += 1) await star(`Klicktest ${n}`).click();
    await expect(page.locator('#iStars')).toContainText('8 von 8');
    page.expectRefused();
    await star('Klicktest 8').click();
    await expect(page.locator('#iStars')).toHaveText('Alle 8 Kacheln sind vergeben. Nimm zuerst einen Stern weg.');
    await expect(star('Klicktest 8')).toHaveAttribute('aria-pressed', 'false');
    // Kept on the server.
    entra = true;
    await page.reload();
    await expect(page.locator('#iTiles button span').nth(1)).toHaveText('Klicktest 9');
    await expect(tile(page, 'Klicktest Alt')).toBeDisabled();
    await expect(tile(page, 'Klicktest Alt')).toContainText('nicht gefunden');
    await checkPage(page, request, 'tiles from stars');
    await page.unrouteAll({ behavior: 'ignoreErrors' });
    // Deleted with its group; the message form does not offer it any more.
    const nine = (await (await api.get('/api/admin/teams')).json()).teams.find((x) => x.name === 'Klicktest 9');
    await api.delete('/api/admin/teams/' + nine.id);
    expect((await (await api.get('/api/admin/favourites')).json()).favourites).toHaveLength(7);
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
