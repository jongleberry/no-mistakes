import { test } from '@playwright/test'
import * as cart from '../fixtures'
cart.cartTest.use({ baseURL: 'https://example.org/basket/' })
test('piper', async ({ page }) => page.goto('42'))
