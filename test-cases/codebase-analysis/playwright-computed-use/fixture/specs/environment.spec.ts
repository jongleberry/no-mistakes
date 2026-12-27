import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import environment from '../options'

const options = environment()
cartTest.use(options)
test('environment', async ({ page }) => page.goto('tools'))
