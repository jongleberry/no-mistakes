import { test } from 'my-fixtures';
import type { Settings } from './settings';

class Client {
  settings?: Settings;
  constructor(o: Partial<Client>) { Object.assign(this, o); }
}

test('opens settings', async ({ settings }) => {
  const c = new Client({ settings });
  await c.settings?.open();
});
