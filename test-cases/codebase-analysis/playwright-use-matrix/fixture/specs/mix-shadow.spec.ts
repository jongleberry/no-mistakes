import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { shadow } from '../support'
cartTest.use(shadow('baseURL'))
test('tools', async ({ page }) => page.goto('tools'))
