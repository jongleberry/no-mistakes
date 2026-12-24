import { test } from '@playwright/test';
import { withLogin } from '../helpers/navigation';

test('opens the vault', withLogin(async (page) => {
  await page.goto('/vault');
}));
