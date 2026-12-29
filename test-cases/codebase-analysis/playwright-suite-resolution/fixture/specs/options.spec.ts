import { test } from '@playwright/test'
import { test as unknown } from 'fixture-package'

unknown.use({ baseURL: 'https://example.org/cart/' })
test('options', async ({ page }) => page.goto('tools'))
