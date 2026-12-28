import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale } from '../support'

const shared = { baseURL: 'https://example.org/cart/' }
const options = { ...shared, ...locale() }
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
