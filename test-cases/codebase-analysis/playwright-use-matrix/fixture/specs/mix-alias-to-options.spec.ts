import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const options = { locale: 'fr' }
const alias = options
alias.baseURL = 'https://example.org/cart/'
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
