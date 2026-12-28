import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { shadowArrow } from '../support'
cartTest.use(shadowArrow('baseURL'))
test('tools', async ({ page }) => page.goto('tools'))
