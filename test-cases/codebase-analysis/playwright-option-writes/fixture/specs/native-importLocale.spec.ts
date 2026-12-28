import { test } from '@playwright/test'
import { imported as options } from '../options'

options.locale = 'en'
test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
