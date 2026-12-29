import { test } from '@playwright/test'
import { getOptions } from '../support'
test.use(getOptions())

test('tools', async ({ page }) => page.goto('tools'))
