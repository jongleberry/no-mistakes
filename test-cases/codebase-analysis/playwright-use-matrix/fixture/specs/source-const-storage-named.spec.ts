import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const options = { storageState: 'state.json' }
namedTest.use(options)

test('tools', async ({ page }) => page.goto('tools'))
