import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

cartTest.use({ [process.env.KEY]: 'fr' })
test('tools', async ({ page }) => page.goto('tools'))
