import { test } from '@playwright/test';

const seedUser = 'INSERT INTO users (id) VALUES (1)';

test('lists users', async () => {
  console.log(seedUser);
});
