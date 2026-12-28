import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const options = { locale: 'fr' }
const alias = options
options.baseURL = 'https://example.org/cart/'
cartTest.use(alias)
test('tools', async ({ page }) => page.goto('tools'))
