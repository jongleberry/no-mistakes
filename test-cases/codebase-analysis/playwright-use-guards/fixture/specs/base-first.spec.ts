import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { pageFactory, makeOptions } from '../support'

cartTest.use(makeOptions())
cartTest.use(pageFactory())
test('tools', async ({ page }) => page.goto('tools'))
