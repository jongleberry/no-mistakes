import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ [process.env.KEY]: 'https://example.org/cart/' })

test('tools', async ({ page }) => page.goto('tools'))
