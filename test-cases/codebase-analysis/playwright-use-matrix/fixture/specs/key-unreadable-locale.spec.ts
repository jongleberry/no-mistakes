import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ [process.env.KEY]: 'fr' })

test('tools', async ({ page }) => page.goto('tools'))
