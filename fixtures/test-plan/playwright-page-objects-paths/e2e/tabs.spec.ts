import { test } from './support/test';

test('opens the tab under test', async ({ app }) => {
  await app.settings.openTab(process.env.SETTINGS_TAB!);
});
