import { test, make } from 'my-fixtures';
import type { Settings } from './settings';

class Client {
  settings?: Settings;
  init() { this.settings ??= make(); }
}

test('opens settings', async () => {
  const c = new Client();
  c.init();
  await c.settings?.open();
});
