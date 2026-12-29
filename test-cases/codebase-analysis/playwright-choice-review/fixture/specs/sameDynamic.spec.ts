import { test } from '@playwright/test'

const options = { baseURL: process.env.SITE }
test.use(process.env.CI ? options : options)
test('same dynamic', async ({ page }) => page.goto('tools'))
