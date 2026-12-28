import { test } from '@playwright/test'
import defaultTest from '../fixtures'
const options = { baseURL: 'https://example.org/cart/' }
defaultTest.use(options)

test('tools', async ({ page }) => page.goto('tools'))
