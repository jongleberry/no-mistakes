import { test } from '@playwright/test'
import { derived, makeOptions } from '../support'

const cart = derived()
cart.use(makeOptions())
cart.describe('inner', () => {
  cart.use({ baseURL: 'https://example.org/photo/' })
  test('tools', async ({ page }) => page.goto('tools'))
})
