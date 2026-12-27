import { test } from '@playwright/test'
import { test as cartTest } from '../fixtures'
cartTest.use({ locale: 'en' })
test('fruit', async ({ page }) => page.goto('tools'))
