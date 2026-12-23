// Notification groups that integrations use: a group in use is not deleted and the page says where
// it is used, a new name is followed, and a name left over from an older version gets a warning.
const { test, expect, signIn, checkPage } = require('./fixtures');

test('integrations and their notification groups', async ({ page, request, api }) => {
  const made = await (await api.post('/api/admin/teams', { data: { name: 'Klicktest Lager', targets: ['host:PC-LAGER-*'] } })).json();
  const { integration } = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Zabbix', unmatched: 'publish', targets: ['team:Klicktest Lager'] } })).json();
  try {
    await signIn(page);
    await page.goto('/#settings/groups');
    await page.reload();
    const group = page.locator('#teams .item', { hasText: 'Klicktest Lager' });
    page.expectRefused();
    await group.getByRole('button', { name: 'Löschen' }).click();
    await expect(page.locator('#teamsMsg')).toHaveText('Klicktest Lager: Diese Gruppe wird in einer Integration verwendet: Klicktest Zabbix');
    // The answer belongs to that click: another page and back, or editing the group, takes it away.
    await page.locator('#nav [data-tab="incidents"]').click();
    await page.locator('#nav [data-tab="settings"]').click();
    await expect(group).toBeVisible();
    await expect(page.locator('#teamsMsg')).toHaveText('');
    page.expectRefused();
    await group.getByRole('button', { name: 'Löschen' }).click();
    await expect(page.locator('#teamsMsg')).toContainText('Klicktest Zabbix');
    await group.getByRole('button', { name: 'Bearbeiten' }).click();
    await expect(page.locator('#teamsMsg')).toHaveText('');
    await page.locator('#tName').fill('Klicktest Versand');
    await page.locator('#teamSave').click();
    await expect(page.locator('#teamMsg')).toHaveText('Gespeichert.');
    // "Saved." goes with the next input and with the next group opened.
    await page.locator('#tName').fill('K');
    await expect(page.locator('#teamMsg')).toHaveText('');
    await page.locator('#tName').fill('');
    const renamed = page.locator('#teams .item', { hasText: 'Klicktest Versand' });
    await renamed.getByRole('button', { name: 'Bearbeiten' }).click();
    await page.locator('#teamSave').click();
    await expect(page.locator('#teamMsg')).toHaveText('Gespeichert.');
    await renamed.getByRole('button', { name: 'Bearbeiten' }).click();
    await expect(page.locator('#teamMsg')).toHaveText('');
    await page.locator('#teamCancel').click();

    await page.locator('#settingsNav [data-sub="monitoring"]').click();
    const row = page.locator('#integrations .item', { hasText: 'Klicktest Zabbix' });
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
