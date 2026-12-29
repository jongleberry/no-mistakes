import { test } from '@playwright/test'
import { none, quiet } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? none : quiet) })
test('imported-object-none-alone', async ({ page }) => page.goto('tools'))
