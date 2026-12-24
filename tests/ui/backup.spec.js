// Settings → Backup (0.13): a download needs a password and is encrypted; a restore shows a
// preview first and saves the state before; backups on the server can be made and deleted.
// Format, refusals and the restore itself in depth: scripts/backup-test.sh.
const fs = require('fs');
const { test, expect, signIn, checkPage } = require('./fixtures');

test('download, restore and backups on the server', async ({ page, request, api }, testInfo) => {
  const nameNow = async () => (await (await api.get('/api/meta')).json()).name;
  const rename = async (name) => {
    const s = await (await api.get('/api/admin/settings')).json();
    expect((await api.put('/api/admin/settings', { data: { ...s, name } })).ok()).toBeTruthy();
  };
  await rename('Vor der Sicherung');
  await signIn(page);
  await page.goto('/#settings/backup');
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Sicherung herunterladen' })).toBeVisible();
  await expect(page.locator('#bkAutoHint code')).toHaveText(/\/backups$/);
  await checkPage(page, request, 'backup page');

  // No download without a fitting password.
  const msg = page.locator('#bkMsg');
  await page.getByRole('button', { name: 'Sicherung herunterladen' }).click();
  await expect(msg).toHaveText(/Gib zuerst ein Passwort/);
  await page.locator('#bkPassword').fill('zu kurz');
  await page.locator('#bkPassword2').fill('zu kurz');
  await page.getByRole('button', { name: 'Sicherung herunterladen' }).click();
  await expect(msg).toHaveText('Das Passwort braucht mindestens 10 Zeichen');
  const password = 'ein langes Passwort';
  await page.locator('#bkPassword').fill(password);
  await page.locator('#bkPassword2').fill(password + '!');
  await page.getByRole('button', { name: 'Sicherung herunterladen' }).click();
  await expect(msg).toHaveText('Die beiden Passwörter sind verschieden.');
  await page.locator('#bkPassword2').fill(password);
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Sicherung herunterladen' }).click()]);
  expect(download.suggestedFilename()).toMatch(/^notiflag-backup-\d{4}-\d\d-\d\d-\d{6}\.nfbackup$/);
  const saved = testInfo.outputPath(download.suggestedFilename());
  await download.saveAs(saved);
  expect(fs.readFileSync(saved).subarray(0, 15).toString()).toBe('NOTIFLAG BACKUP');
  await expect(msg).toHaveText(/Sicherung heruntergeladen/);

  // Restore: wrong password, then the preview, then the restore.
  await rename('Nach der Sicherung');
  const restoreMsg = page.locator('#bkRestoreMsg');
  await page.locator('#bkFile').setInputFiles(saved);
  await page.locator('#bkRestorePassword').fill('falsches Passwort');
  page.expectRefused();
  await page.getByRole('button', { name: 'Sicherung prüfen' }).click();
  await expect(restoreMsg).toHaveText(/^Falsches Passwort/);
  await page.locator('#bkRestorePassword').fill(password);
  await page.getByRole('button', { name: 'Sicherung prüfen' }).click();
  const preview = page.locator('#bkPreview');
  await expect(preview).toContainText('„Vor der Sicherung“');
  await expect(preview.locator('th')).toContainText(['', 'In der Sicherung', 'Jetzt']);
  await expect(preview.getByRole('row', { name: /Meldungen/ })).toBeVisible();
  await checkPage(page, request, 'restore preview');
  expect(await nameNow()).toBe('Nach der Sicherung');
  await preview.getByRole('button', { name: 'Alle Daten durch diese Sicherung ersetzen' }).click();
  await expect(restoreMsg).toHaveText(/^Wiederhergestellt\. Der Stand davor liegt auf dem Server/);
  await expect(preview).toBeHidden();
  expect(await nameNow()).toBe('Vor der Sicherung');
  // The page shows the restored settings.
  await page.getByRole('tab', { name: 'Erscheinungsbild' }).click();
  await expect(page.locator('#sName')).toHaveValue('Vor der Sicherung');
  await page.getByRole('tab', { name: 'Sicherung' }).click();

  // The state before is in the list; one more by hand, then deleted again.
  const list = page.locator('#bkList');
  await expect(list).toContainText('Vor einer Wiederherstellung');
  await page.getByRole('button', { name: 'Jetzt eine Sicherung auf dem Server anlegen' }).click();
  await expect(page.locator('#bkListMsg')).toHaveText(/^Sicherung auf dem Server angelegt \(\d+ KB\)\.$/);
  const manual = list.getByRole('row', { name: /Von Hand/ });
  await expect(manual).toHaveCount(1);
  await checkPage(page, request, 'backups on the server');
  await manual.getByRole('button', { name: 'Löschen' }).click();
  await expect(list.getByRole('row', { name: /Von Hand/ })).toHaveCount(0);

  // Keeping automatic backups is a setting.
  await page.locator('#bkKeep').fill('3');
  await expect(page.locator('#setCount')).toHaveText('1 Änderung nicht gespeichert');
  await page.locator('#bkKeep').press('Enter');
  await expect(page.locator('#settingsMsg')).toHaveText('Gespeichert.');
  expect((await (await api.get('/api/admin/settings')).json()).backup_keep).toBe(3);
  // The page fixture accepted both questions.
  expect(page.dialogs).toEqual([expect.stringMatching(/^Alle Daten dieses Servers/), expect.stringMatching(/^Die Sicherung vom .* löschen\?$/)]);
});
