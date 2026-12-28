import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { removed as options } from '../options'

extended.use(options)
test('tools', async ({ page }) => page.goto('tools'))
