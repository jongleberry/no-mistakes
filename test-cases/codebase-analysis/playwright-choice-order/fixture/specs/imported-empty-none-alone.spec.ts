import { test } from '@playwright/test'
import { none } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? none : {}) })
test('imported-empty-none-alone', async ({ page }) => page.goto('tools'))
