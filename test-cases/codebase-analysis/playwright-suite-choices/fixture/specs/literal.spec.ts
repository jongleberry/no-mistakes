import { test } from '@playwright/test'

test.use({ baseURL: 'https://example.org/cart/' })
test('literal', async ({ page }) => page.goto('tools'))
