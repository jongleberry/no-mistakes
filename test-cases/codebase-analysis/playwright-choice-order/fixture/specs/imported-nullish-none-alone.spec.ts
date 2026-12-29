import { test } from '@playwright/test'
import { none, quiet } from '../options'

const flag = process.env.CI
test.use({ ...((flag ? none : undefined) ?? quiet) })
test('imported-nullish-none-alone', async ({ page }) => page.goto('tools'))
