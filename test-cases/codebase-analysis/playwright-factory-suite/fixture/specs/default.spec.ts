import { test } from '@playwright/test'
import createCartTest from '../default'
import { makeOptions } from '../support'

const cart = createCartTest()
cart.use(makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
