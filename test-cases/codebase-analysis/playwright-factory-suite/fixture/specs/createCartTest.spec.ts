import { test } from '@playwright/test'
import { createCartTest, makeOptions } from '../support'

const cartTest = createCartTest()
cartTest.use(makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
