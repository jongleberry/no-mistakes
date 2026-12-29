import { test } from '@playwright/test'
import { same, peer } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? same : peer) })
test('imported-object-same-alone', async ({ page }) => page.goto('tools'))
