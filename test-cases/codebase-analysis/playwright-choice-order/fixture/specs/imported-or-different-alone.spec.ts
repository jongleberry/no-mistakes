import { test } from '@playwright/test'
import { different, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag && different) || peer) })
test('imported-or-different-alone', async ({ page }) => page.goto('tools'))
