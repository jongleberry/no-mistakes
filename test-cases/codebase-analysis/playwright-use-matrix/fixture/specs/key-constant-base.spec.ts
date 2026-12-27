import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const key = 'baseURL'
namedTest.use({ [key]: 'https://example.org/cart/' })

test('tools', async ({ page }) => page.goto('tools'))
