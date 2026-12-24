import { test as base } from '@playwright/test';
import { InvitesPage, MembersPage } from '../pages/path-pages';

const test = base.extend<{ app: { members: MembersPage; invites: InvitesPage } }>({
  app: async ({ page }, use) => {
    await use({ members: new MembersPage(page), invites: new InvitesPage(page) });
  },
});

test('opens the members', async ({ app }) => {
  await app.members.open();
});
