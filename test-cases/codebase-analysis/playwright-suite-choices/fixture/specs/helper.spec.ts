import { test } from '@playwright/test'
import { locale } from '../options'

test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : locale())
test('helper', async ({ page }) => page.goto('tools'))
