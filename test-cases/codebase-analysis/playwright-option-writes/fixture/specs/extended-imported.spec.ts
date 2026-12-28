import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { imported as options } from '../options'

options.baseURL = 'https://example.org/cart/'
extended.use(options)
test('tools', async ({ page }) => page.goto('tools'))
