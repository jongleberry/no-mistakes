import { test } from '@playwright/test'
import * as cart from '../fixtures'
cart.test.use({ baseURL: 'https://example.org/basket/' })
test('fruit', async ({ page }) => page.goto('42'))
