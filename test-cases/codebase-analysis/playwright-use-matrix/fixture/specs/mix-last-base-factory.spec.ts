import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const key = 'baseURL'
const options = () => ({ [key]: 'https://example.org/cart/', baseURL: 'https://example.org/cart/' })
cartTest.use(options())
test('tools', async ({ page }) => page.goto('tools'))
