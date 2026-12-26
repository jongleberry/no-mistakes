import { test } from '@playwright/test'
test['use']({ baseURL: 'https://example.org/cart/' })
test('basket', async ({ page }) => page.goto('42'))
