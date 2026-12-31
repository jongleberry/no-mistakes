import { test } from 'my-fixtures';
import type { Settings } from './settings';

class Client {
  settings?: Settings;
  constructor(settings: Settings) { this.settings = settings; }
}

test('opens settings', async ({ settings }) => {
  const c = new Client(settings);
  await c.settings?.open();
});
