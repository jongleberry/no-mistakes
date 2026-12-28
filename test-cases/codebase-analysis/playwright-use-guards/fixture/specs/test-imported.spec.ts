import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { importedCall } from '../support'

cartTest.use(importedCall())
test('tools', async ({ page }) => page.goto('tools'))
