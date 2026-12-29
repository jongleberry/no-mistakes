import { test } from '@playwright/test'
import { attempt as options } from '../options'

test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
