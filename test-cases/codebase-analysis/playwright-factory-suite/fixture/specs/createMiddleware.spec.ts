import { test } from '@playwright/test'
import { createMiddleware, makeOptions } from '../support'

const cartTest = createMiddleware()
cartTest.use(makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
