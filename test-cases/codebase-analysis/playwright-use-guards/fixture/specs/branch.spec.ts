import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale } from '../support'

cartTest.use(process.env.CART ? locale() : { baseURL: 'https://example.org/cart/' })
test('tools', async ({ page }) => page.goto('tools'))
