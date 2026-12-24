import { test } from '../fixtures/test';
import { runSteps } from '../helpers/steps';

test('runs each step', async ({ settingsPage, page }) => {
  const steps = [() => settingsPage.open()];
  await runSteps(...steps, async () => {
    await page.goto('/after-spread');
  });
});
