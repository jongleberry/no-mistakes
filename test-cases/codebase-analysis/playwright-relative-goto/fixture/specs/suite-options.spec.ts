import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { options } from '../options'
cartTest.use(options)
test('basket', async ({ page }) => page.goto('42'))
