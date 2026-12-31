import { test } from 'my-fixtures';
import type { Settings } from './settings';

class Client {
  settings?: Settings;
  constructor(o: any) { ({ settings: this.settings } = o); }
}

test('opens settings', async ({ settings }) => {
  const c = new Client({ settings });
  await c.settings?.open();
});
