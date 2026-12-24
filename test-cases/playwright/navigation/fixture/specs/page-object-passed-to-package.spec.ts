import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';
import { runScenario } from 'scenario-runner';

test('runs every step', async ({ page }) => {
  await runScenario(new SettingsPage(page));
});
