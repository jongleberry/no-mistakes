import { test } from '@playwright/test'
import { pageKey as options } from '../options'

test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
