import { test } from '@playwright/test'
test('return to the guide', async ({ page }) => page.goto('../docs/guide'))
