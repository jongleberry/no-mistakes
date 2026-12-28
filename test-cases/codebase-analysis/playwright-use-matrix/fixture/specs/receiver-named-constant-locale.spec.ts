import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const key = 'locale'
namedTest.use({ [key]: 'fr' })

test('tools', async ({ page }) => page.goto('tools'))
