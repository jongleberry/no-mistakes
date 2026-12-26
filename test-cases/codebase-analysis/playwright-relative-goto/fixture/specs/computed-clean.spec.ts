import { test } from '@playwright/test'
test['use']({ locale: 'en' })
test('studio', async ({ page }) => page.goto('tools'))
