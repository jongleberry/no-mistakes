import { test } from '@playwright/test'
test('return to the orchard', async ({ page }) => page.goto('../docs/'))
