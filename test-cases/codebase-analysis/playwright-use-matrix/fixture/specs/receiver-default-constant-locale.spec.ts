import { test } from '@playwright/test'
import defaultTest from '../fixtures'
const key = 'locale'
defaultTest.use({ [key]: 'fr' })

test('tools', async ({ page }) => page.goto('tools'))
