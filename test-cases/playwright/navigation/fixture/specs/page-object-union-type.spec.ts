import { test } from 'company-test-kit';
import type * as pages from '../pages';
import type { SettingsPage } from '../pages/settings-page';

test('opens the account', async ({ current }) => {
  const account = current as pages.AccountPage | undefined;
  await account?.open();
  await (<SettingsPage>current).openBilling();
});
