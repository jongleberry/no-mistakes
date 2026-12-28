import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale } from '../support'

const options = { ...locale(), baseURL: 'https://example.org/cart/' }
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
