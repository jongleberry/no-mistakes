import { test } from '@playwright/test'

test.use({ viewport: { width: 800, height: 600 } })
test.use({ baseURL: 'http://localhost/admin/' })
test('settings', async ({ page }) => page.goto('settings'))
