import { test, fill } from 'my-fixtures';
import type { Settings } from './settings';

class Client {
  settings?: Settings;
}

test('opens settings', async () => {
  const c = new Client();
  fill(c);
  await c.settings?.open();
});
