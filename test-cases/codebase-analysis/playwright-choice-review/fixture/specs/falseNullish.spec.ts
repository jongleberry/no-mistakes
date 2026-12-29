import { test } from '@playwright/test'
import { different, same } from '../options'

test.use({ ...((process.env.CI ? same : false) ?? different) })
test('false is not nullish', async ({ page }) => page.goto('tools'))
