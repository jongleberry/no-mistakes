import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const key = 'baseURL'
const options = () => ({ baseURL: 'https://example.org/cart/', [key]: 'https://example.org/cart/' })
cartTest.use(options())
test('tools', async ({ page }) => page.goto('tools'))
