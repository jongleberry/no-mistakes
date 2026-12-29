import { test } from '@playwright/test'
import { different } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? different : undefined) })
test('imported-undefined-different-alone', async ({ page }) => page.goto('tools'))
