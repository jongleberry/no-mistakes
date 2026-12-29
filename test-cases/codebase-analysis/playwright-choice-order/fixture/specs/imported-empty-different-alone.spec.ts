import { test } from '@playwright/test'
import { different } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? different : {}) })
test('imported-empty-different-alone', async ({ page }) => page.goto('tools'))
