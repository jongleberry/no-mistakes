import { test } from 'my-fixtures';
import type { Settings } from './settings';

class App {
  settings?: Settings;
}

async function go(app: App) {
  await app.settings?.open();
}

test('opens settings', async ({ app }) => {
  await go(app);
});
