import { createSteps } from 'company-steps';
import { test } from '../fixtures/test';

const { Given } = createSteps(test);

Given('I open settings', async ({ settingsPage }) => {
  await settingsPage.open();
});
