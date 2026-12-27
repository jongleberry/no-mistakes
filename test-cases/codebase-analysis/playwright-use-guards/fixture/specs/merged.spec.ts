import { test } from '@playwright/test'
import { cartTest } from '../merged'
import { importedOptions } from '../support'

cartTest.use(importedOptions)
test('tools', async ({ page }) => page.goto('tools'))
