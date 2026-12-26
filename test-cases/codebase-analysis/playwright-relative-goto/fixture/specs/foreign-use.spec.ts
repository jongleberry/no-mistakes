import { test } from '@playwright/test'
import { test as cartTest } from '../fixtures'
cartTest.use({ baseURL: 'https://example.org/basket/' })
test('fruit', async ({ page }) => page.goto('42'))
