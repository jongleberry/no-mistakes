import { test } from 'my-fixtures';
import type { Settings } from './settings';

class Client {
  settings?: Settings;
}

class Child extends Client {
  constructor(settings: Settings) {
    super();
    this.settings = settings;
  }
}

test('opens settings', async ({ settings }) => {
  const c = new Child(settings);
  await c.settings?.open();
});
