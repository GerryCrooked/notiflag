// The server's settings for all tests: German, silent alarm allowed, two notification groups.
const { request } = require('@playwright/test');

module.exports = async () => {
  const api = await request.newContext({
    baseURL: process.env.UI_TEST_BASE,
    extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_ADMIN },
  });
  const ok = async (res) => { if (!res.ok()) throw new Error(`${res.url()}: ${res.status()} ${await res.text()}`); return res; };
  for (const name of ['Empfang', 'EDV']) {
    await ok(await api.post('/api/admin/teams', { data: { name, targets: [`host:PC-${name.toUpperCase()}-*`] } }));
  }
  const settings = await (await ok(await api.get('/api/admin/settings'))).json();
  await ok(await api.put('/api/admin/settings', { data: { ...settings, language: 'de', alarm_enabled: true } }));
  await api.dispose();
};
