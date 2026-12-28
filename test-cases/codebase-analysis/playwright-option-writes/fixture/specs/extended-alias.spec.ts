import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { alias as options } from '../options'

extended.use(options)
test('tools', async ({ page }) => page.goto('tools'))
