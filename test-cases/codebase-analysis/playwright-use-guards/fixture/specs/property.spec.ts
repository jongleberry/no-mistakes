import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { makeOptions } from '../support'

const config = { options: makeOptions() }
cartTest.use(config.options)
test('tools', async ({ page }) => page.goto('tools'))
