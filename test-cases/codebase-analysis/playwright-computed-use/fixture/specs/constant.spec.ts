import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { makeOptions } from '../options'

const options = makeOptions()
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
