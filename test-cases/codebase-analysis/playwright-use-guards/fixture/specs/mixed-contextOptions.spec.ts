import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale } from '../support'

cartTest.use({ ...locale(), contextOptions: {} })
test('tools', async ({ page }) => page.goto('tools'))
