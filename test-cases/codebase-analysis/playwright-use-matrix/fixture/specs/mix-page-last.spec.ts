import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const key = 'page'
const options = () => ({ [key]: replacementPage, baseURL: 'https://example.org/cart/' })
cartTest.use(options())
test('tools', async ({ page }) => page.goto('tools'))
