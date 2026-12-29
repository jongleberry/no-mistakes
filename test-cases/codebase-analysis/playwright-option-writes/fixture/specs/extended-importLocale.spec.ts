import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { imported as options } from '../options'

options.locale = 'en'
extended.use(options)
test('tools', async ({ page }) => page.goto('tools'))
