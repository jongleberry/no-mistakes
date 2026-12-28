import { test } from '@playwright/test'
import { alias as options } from '../options'

test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
