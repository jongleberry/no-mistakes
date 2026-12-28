import { test } from '@playwright/test'
import { derived, changeBase, settings, harmless } from '../support'

const cart = derived()
test.describe('alternate base', () => {
  cart.use(changeBase())
  test('moved', async ({ page }) => page.goto('tools'))
})
test.describe('held page', () => {
  cart.use(settings)
  test('replaced', async ({ page }) => page.goto('tools'))
})
test.describe('inline', () => {
  cart.use({ context: {} })
  test('custom', async ({ page }) => page.goto('tools'))
})
test.describe('locale', () => {
  cart.use(harmless())
  test('ordinary', async ({ page }) => page.goto('tools'))
})
