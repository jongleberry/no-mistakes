import { test } from 'company-test-kit';
import type { AccountPage } from '../pages/account-page';

class Portal {
  account!: AccountPage;
}

test('opens the account', async ({ portal }) => {
  const known: Portal = portal;
  await known.account.open();
});
