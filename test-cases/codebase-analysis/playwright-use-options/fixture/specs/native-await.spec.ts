import { test } from '@playwright/test'
import { asyncOptions } from '../support'
test.use(await asyncOptions())

test('tools', async ({ page }) => page.goto('tools'))
