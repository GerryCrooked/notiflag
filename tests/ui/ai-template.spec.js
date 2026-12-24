// The AI template beside "Import…" (0.12, B4): one per kind of rules, in the language of the page.
// What is inside and that the example imports is checked by scripts/alarm-test.sh.
const fs = require('fs');
const { test, expect, signIn, checkPage } = require('./fixtures');

for (const [kind, hash, tools, file] of [
  ['alarm', '#rules/alarm', '#alarmIo', 'notiflag-alarm-rules-ki-vorlage.zip'],
  ['monitoring', '#rules/monitoring', '#rulesIo', 'notiflag-monitoring-rules-ki-vorlage.zip'],
]) {
  test(`AI template for ${kind} rules`, async ({ page, request }, testInfo) => {
    await signIn(page);
    await page.goto('/' + hash);
    await page.reload();
    await page.locator(kind === 'monitoring' ? '#rulesIoOpen' : '#alarmIoOpen').click();
    const bar = page.locator(tools + ' .rtools').first();
    const button = bar.getByRole('button', { name: 'KI-Vorlage' });
    await expect(button).toBeVisible();
    await expect(button).toHaveAttribute('title', /KI-Assistent/);
    // Right after "Import…", so that it is found where it is needed.
    await expect(bar.locator('button')).toContainText(['Exportieren', 'Importieren…', 'KI-Vorlage']);
    const [download] = await Promise.all([page.waitForEvent('download'), button.click()]);
    expect(download.suggestedFilename()).toBe(file);
    const saved = testInfo.outputPath(file);
    await download.saveAs(saved);
    // A stored ZIP: names and texts are readable as they are.
    const data = fs.readFileSync(saved).toString('utf8');
    expect(data.startsWith('PK')).toBeTruthy();
    for (const part of ['LIESMICH.md', 'prompt.md', 'beispiel.json', `notiflag-${kind}-rules.v${kind === 'alarm' ? 1 : 2}.schema.json`,
      'Datenschutz', '`team:EDV`', 'frag mich']) expect(data).toContain(part);
    await checkPage(page, request, `AI template, ${kind}`);
  });
}
