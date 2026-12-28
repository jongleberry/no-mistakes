import { test } from '@playwright/test'
import defaultTest from '../fixtures'
import { baseOptions } from '../support'
defaultTest.use({ ...baseOptions })

test('tools', async ({ page }) => page.goto('tools'))
