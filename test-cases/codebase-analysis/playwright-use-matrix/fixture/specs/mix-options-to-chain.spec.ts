import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const options = { locale: 'fr' }
const alias = options
const chain = alias
options.baseURL = 'https://example.org/cart/'
cartTest.use(chain)
test('tools', async ({ page }) => page.goto('tools'))
