import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const key = 'storageState'
namedTest.use({ [key]: 'state.json' })

test('tools', async ({ page }) => page.goto('tools'))
