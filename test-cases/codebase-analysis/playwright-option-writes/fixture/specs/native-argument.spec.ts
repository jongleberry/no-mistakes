import { test } from '@playwright/test'
import { argument as options } from '../options'

test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
