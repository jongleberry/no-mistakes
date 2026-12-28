import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

const key = 'locale'
cartTest.use({ [key]: 'fr' })
test('tools', async ({ page }) => page.goto('tools'))
