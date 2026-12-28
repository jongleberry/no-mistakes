import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

const key = 'locale'
const options = { [key]: 'fr' }
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
