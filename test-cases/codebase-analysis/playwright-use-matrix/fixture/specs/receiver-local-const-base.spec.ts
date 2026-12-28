import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const localTest = namedTest.extend({})
const options = { baseURL: 'https://example.org/cart/' }
localTest.use(options)

test('tools', async ({ page }) => page.goto('tools'))
