import { test } from '@playwright/test'
import { different, peer } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? different : peer) })
test('imported-object-different-alone', async ({ page }) => page.goto('tools'))
