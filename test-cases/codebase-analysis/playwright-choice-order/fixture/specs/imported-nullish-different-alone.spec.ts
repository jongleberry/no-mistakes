import { test } from '@playwright/test'
import { different, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag ? different : undefined) ?? peer) })
test('imported-nullish-different-alone', async ({ page }) => page.goto('tools'))
