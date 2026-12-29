import { test } from '@playwright/test'
import { dynamic, peer } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? dynamic : peer) })
test('imported-object-dynamic-alone', async ({ page }) => page.goto('tools'))
