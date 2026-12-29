import { test } from '@playwright/test'
import { same, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag ? same : undefined) ?? peer) })
test('imported-nullish-same-alone', async ({ page }) => page.goto('tools'))
