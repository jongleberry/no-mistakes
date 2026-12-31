import { test, type Page } from '@playwright/test';
import { inspect } from 'opaque';
import type { Tree } from './tree';

class Client {
  tree?: Tree;
  run(page: Page) {
    inspect(this.tree);
    return page.goto('/other');
  }
}

test('inspects the tree', async ({ page }) => {
  await new Client().run(page);
});
