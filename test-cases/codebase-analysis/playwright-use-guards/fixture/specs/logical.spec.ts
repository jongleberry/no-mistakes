import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { makeOptions } from '../support'

cartTest.use(process.env.CART && makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
