import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { desktop } from '../support'
cartTest.use(desktop())
test('tools', async ({ page }) => page.goto('tools'))
