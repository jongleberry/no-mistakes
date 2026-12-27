import { test } from '@playwright/test'
import * as cart from '../fixtures'
cart.cartTest.use({ locale: 'fr' })
test('piper', async ({ page }) => page.goto('tools'))
