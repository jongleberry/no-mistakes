import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const options = { locale: 'fr' }
const alias = options
const chain = alias
chain.baseURL = 'https://example.org/cart/'
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
