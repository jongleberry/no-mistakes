import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const options = { baseURL: 'https://example.org/cart/' }
namedTest.use(options)

test('tools', async ({ page }) => page.goto('tools'))
