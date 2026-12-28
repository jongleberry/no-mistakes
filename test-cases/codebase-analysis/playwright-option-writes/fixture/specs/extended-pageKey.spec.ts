import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { pageKey as options } from '../options'

extended.use(options)
test('tools', async ({ page }) => page.goto('tools'))
