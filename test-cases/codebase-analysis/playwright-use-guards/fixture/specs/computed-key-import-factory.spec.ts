import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { computedLocale } from '../support'

cartTest.use(computedLocale())
test('tools', async ({ page }) => page.goto('tools'))
