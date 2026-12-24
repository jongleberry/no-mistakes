import { test } from '@playwright/test';
import { carousel } from 'company-carousel';

test('moves the carousel', async () => {
  await carousel.goto();
  await carousel.goto(undefined);
});
