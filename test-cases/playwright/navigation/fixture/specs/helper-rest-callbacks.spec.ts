import { test } from '../fixtures/test';
import { runSteps } from '../helpers/steps';

test('runs each step', async ({ settingsPage }) => {
  await runSteps(
    () => settingsPage.open(),
    () => settingsPage.openBilling(),
  );
});
