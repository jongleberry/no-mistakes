import { test } from 'my-fixtures';
import type { Settings } from './settings';

class Client {
  settings?: Settings;
}

test('opens settings', async ({ settings }) => {
  const c = new Client();
  Object.assign(c, { settings });
  await c.settings?.open();
});
