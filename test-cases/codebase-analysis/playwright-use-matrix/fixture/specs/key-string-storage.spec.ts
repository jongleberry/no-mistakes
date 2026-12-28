import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ 'storageState': 'state.json' })

test('tools', async ({ page }) => page.goto('tools'))
