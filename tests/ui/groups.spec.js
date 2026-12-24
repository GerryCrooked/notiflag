// Notification groups that integrations use: a group in use is not deleted and the page says where
// it is used, a new name is followed, and a name left over from an older version gets a warning.
const { test, expect, signIn, checkPage } = require('./fixtures');

test('integrations and their notification groups', async ({ page, request, api }) => {
  const made = await (await api.post('/api/admin/teams', { data: { name: 'Klicktest Lager', targets: ['host:PC-LAGER-*'] } })).json();
  const { integration } = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Zabbix', unmatched: 'publish', targets: ['team:Klicktest Lager'] } })).json();
  try {
    await signIn(page);
    await page.goto('/#deploy/groups');
    await page.reload();
    const group = page.locator('#teams .team', { hasText: 'Klicktest Lager' });
    await group.click();
    page.expectRefused();
    await page.locator('#teamDelete').click();
    await expect(page.locator('#teamMsg')).toHaveText('Diese Gruppe wird in einer Quelle verwendet: Klicktest Zabbix');
    // The answer belongs to that click: another page and back, or changing the group, takes it away.
    await page.locator('#nav [data-tab="incidents"]').click();
    await page.locator('#nav [data-tab="deploy"]').click();
    await expect(group).toBeVisible();
    await expect(page.locator('#teamMsg')).toHaveText('');
    page.expectRefused();
    await page.locator('#teamDelete').click();
    await expect(page.locator('#teamMsg')).toContainText('Klicktest Zabbix');
    await page.locator('#tName').fill('Klicktest Versand');
    await expect(page.locator('#teamMsg')).toHaveText('');
    await page.locator('#teamSave').click();
    await expect(page.locator('#teamMsg')).toHaveText('Gespeichert.');
    // "Saved." goes with the next input and with the next group opened.
    await page.locator('#tName').fill('K');
    await expect(page.locator('#teamMsg')).toHaveText('');
    await page.locator('#tName').fill('Klicktest Versand');
    await expect(page.locator('#teamSave')).toHaveText('Alles gespeichert');
    await page.locator('#tName').fill('Klicktest Versand 2');
    await page.locator('#teamSave').click();
    await expect(page.locator('#teamMsg')).toHaveText('Gespeichert.');
    await page.locator('#teamNew').click();
    await expect(page.locator('#teamMsg')).toHaveText('');
    await page.locator('#teamCancel').click();

    await page.locator('#nav [data-tab="monitoring"]').click();
    const row = page.locator('#integrations .source', { hasText: 'Klicktest Zabbix' });
    await expect(row).toContainText('Klicktest Versand');
    await expect(row.locator('.warn')).toHaveCount(0);
    // A name left over from an older version: such a state cannot be made any more, so the answer is put in place.
    const list = await (await api.get('/api/admin/integrations')).json();
    expect(list.integrations.find((i) => i.id === integration.id).missing_teams).toEqual([]);
    for (const i of list.integrations) if (i.id === integration.id) Object.assign(i, { targets: ['team:Klicktest Alt'], missing_teams: ['Klicktest Alt'] });
    await page.route('**/api/admin/integrations', (route) => route.fulfill({ json: list }));
    await page.reload();
    await expect(row.locator('.warn')).toHaveText('Gruppe „Klicktest Alt“ gibt es nicht mehr: Alarme ohne Regel erreichen über sie niemanden');
    await checkPage(page, request, 'integration with a missing group');
    await page.unroute('**/api/admin/integrations');
  } finally {
    await api.delete('/api/admin/integrations/' + integration.id);
    expect((await api.delete('/api/admin/teams/' + made.id)).ok()).toBeTruthy();
  }
});

test('groups: the list, the editor beside it, and where a group is used', async ({ page, request, api }) => {
  const made = [];
  for (const [name, targets] of [['Klicktest Empfang', ['host:PC-EMP-*']], ['Klicktest Leitung', ['host:PC-LTG-1', 'host:PC-LTG-2', 'host:PC-LTG-3', 'host:PC-LTG-4']]]) made.push((await (await api.post('/api/admin/teams', { data: { name, targets } })).json()).id);
  const target = ['team:Klicktest Empfang'];
  await api.post('/api/admin/rules', { data: { pattern: 'klicktest/*', title: 'Klicktest Regel', message: '', severity: 'info', targets: target, enabled: true } });
  const { integration } = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Quelle', unmatched: 'draft', targets: target } })).json();
  const incident = await (await api.post('/api/admin/incidents', { data: { title: 'Klicktest Meldung', severity: 'info', targets: target } })).json();
  const row = (name) => page.locator('#teams .team', { hasText: 'Klicktest ' + name });
  const places = page.locator('#tPlaces .place');
  try {
    await signIn(page);
    await page.goto('/#deploy/groups');
    await row('Empfang').click();
    await expect(row('Empfang')).toHaveAttribute('aria-pressed', 'true');
    await expect(row('Empfang')).toBeFocused();
    await expect(row('Empfang')).toContainText('3-mal benutzt');
    await expect(row('Leitung')).toContainText('+1');
    await expect(row('Leitung')).toContainText('Nicht benutzt');
    await expect(places.locator('strong')).toHaveText(['Klicktest Regel', 'Klicktest Quelle', 'Klicktest Meldung']);
    await checkPage(page, request, 'groups');
    // Each place is a way to it.
    await places.nth(0).click();
    await expect(page).toHaveURL(/#rules\/monitoring$/);
    await expect(page.locator('#rPattern')).toHaveValue('klicktest/*');
    await page.goBack();
    await places.nth(1).click();
    await expect(page).toHaveURL(/#monitoring$/);
    await expect(page.locator('#gName')).toHaveValue('Klicktest Quelle');
    await page.locator('#nav [data-tab="deploy"]').click();
    // The search looks at members, too; nothing found is not the same as no groups.
    await page.locator('#tFilter').fill('pc-ltg-4');
    await expect(page.locator('#teams .team')).toHaveCount(1);
    await page.locator('#tFilter').fill('gibt es nicht');
    await expect(page.locator('#teams')).toHaveText('Keine Treffer.');
    await page.locator('#tFilter').fill('');
    // Changes not saved are asked about before another group is opened.
    await page.locator('#tName').fill('Klicktest Empfang neu');
    const asked = page.dialogs.length;
    await row('Leitung').click();
    expect(page.dialogs.length).toBe(asked + 1);
    await expect(page.locator('#tName')).toHaveValue('Klicktest Leitung');
    await expect(page.locator('#tPlaces')).toContainText('Noch nirgends');
    // Deleted by somebody else meanwhile: nothing written is lost.
    await page.locator('#tName').fill('Klicktest Chefs');
    await api.delete('/api/admin/teams/' + made[1]);
    page.expectRefused();
    await page.locator('#teamSave').click();
    await expect(page.locator('#teamMsg')).toContainText('inzwischen gelöscht');
    await page.locator('#teamSave').click();
    await expect(page.locator('#teamMsg')).toHaveText('Gespeichert.');
    await expect(row('Chefs')).toHaveAttribute('aria-pressed', 'true');
    await page.locator('#teamDelete').click();
    await expect(page.locator('#teamMsg')).toHaveText('Gruppe „Klicktest Chefs“ gelöscht.');
    await expect(row('Chefs')).toHaveCount(0);
    // A new one; a name taken is refused at the button, and the entries stay.
    await page.locator('#teamNew').click();
    await expect(page.locator('#tName')).toBeFocused();
    await page.locator('#tName').fill('Klicktest Empfang');
    await page.locator('#tTargets select').selectOption('host');
    await page.locator('#tTargets input[list]').fill('PC-NEU-*');
    page.expectRefused();
    await page.locator('#teamSave').click();
    await expect(page.locator('#teamMsg')).toHaveText('Eine Benachrichtigungsgruppe mit diesem Namen existiert bereits.');
    await expect(page.locator('#tName')).toHaveValue('Klicktest Empfang');
    await page.locator('#teamCancel').click();
    // Half a window: the editor takes the place of the list.
    await page.setViewportSize({ width: 960, height: 768 });
    await expect(page.locator('#teamForm')).toBeHidden();
    await row('Empfang').click();
    await expect(page.locator('#teams')).toBeHidden();
    await page.locator('#teamDesk .tolist').click();
    await expect(row('Empfang')).toBeFocused();
  } finally {
    await api.post(`/api/admin/incidents/${incident.incident ? incident.incident.id : incident.id}/resolve`);
    await api.delete('/api/admin/integrations/' + integration.id);
    await api.put('/api/admin/rules', { data: { rules: [] } });
    for (const x of (await (await api.get('/api/admin/teams')).json()).teams) if (x.name.startsWith('Klicktest')) await api.delete('/api/admin/teams/' + x.id);
  }
});

test('groups: how many desks right now, stars and their order, and groups of the directory', async ({ page, api, request }) => {
  const made = [];
  for (const name of ['Eins', 'Zwei', 'Drei']) made.push((await (await api.post('/api/admin/teams', { data: { name: 'Klicktest ' + name, targets: [`host:PC-ST-${name}`] } })).json()).id);
  const seat = (user, computer) => request.get(`/api/client/state?user=${user}&computer=${computer}`, { headers: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT } });
  await seat('anna', 'PC-ST-Eins'); await seat('ben', 'PC-ST-Eins');
  await page.route('**/api/admin/targets', async (r) => r.fulfill({ json: { ...await (await r.fetch()).json(), directory: true, groups: ['CN=Klicktest Lager,OU=G,DC=firma'], ous: [] } }));
  const row = (name) => page.locator('#teams .teamrow', { hasText: 'Klicktest ' + name });
  try {
    await signIn(page);
    await page.goto('/#deploy/groups');
    await expect(row('Eins')).toContainText('2 Arbeitsplätze');
    await row('Eins').locator('.team').click();
    await expect(page.locator('#tReach')).toContainText(/2\s*Arbeitsplätze/);
    // The number follows what is entered, before it is saved.
    await page.locator('#tTargets').getByRole('button', { name: /entfernen/ }).click();
    await expect(page.locator('#tReach')).toHaveText('Die Zahl erscheint hier, sobald jemand dazugehört.');
    await page.locator('#teamCancel').click();
    await expect(page.locator('#tReach')).toContainText(/2\s*Arbeitsplätze/);
    for (const name of ['Eins', 'Zwei', 'Drei']) await row(name).locator('.star').click();
    await expect(row('Drei').locator('.star')).toBeFocused();
    await expect(page.locator('#teams + *, .teamlist .starnote').first()).toContainText('3 von 8');
    await expect(page.locator('#tTileAt')).toHaveText('Kachel 1 von 3');
    await page.locator('#tBack').click();
    await expect(page.locator('#tTileAt')).toHaveText('Kachel 2 von 3');
    await expect(page.locator('#tBack')).toBeFocused();
    expect((await (await api.get('/api/admin/favourites')).json()).favourites.map((x) => x.target)).toEqual(['team:Klicktest Zwei', 'team:Klicktest Eins', 'team:Klicktest Drei']);
    // The directory: found by the search, only to look at.
    await expect(row('Lager')).toHaveCount(0);
    await page.locator('#tFilter').fill('lager');
    await row('Lager').locator('.team').click();
    await expect(page.locator('#teamHeading')).toHaveText('Klicktest Lager');
    await expect(page.locator('#tForeign')).toHaveText('Gruppe. Mitglieder pflegst du im Verzeichnis, nicht hier.');
    for (const id of ['#tName', '#teamSave', '#teamDelete', '#tTargets']) await expect(page.locator(id)).toBeHidden();
    await expect(page.locator('#tReach')).toContainText(/0\s*Arbeitsplätze/);
    await checkPage(page, request, 'a group of the directory');
    await page.locator('#tFilter').fill('');
    await row('Zwei').locator('.team').click();
    await expect(page.locator('#tName')).toHaveValue('Klicktest Zwei');
  } finally {
    for (const id of made) await api.delete('/api/admin/teams/' + id);
    await page.unrouteAll({ behavior: 'ignoreErrors' });
  }
});
