import { test } from '@playwright/test'
import { imported as options } from '../options'

options.baseURL = 'https://example.org/cart/'
test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
