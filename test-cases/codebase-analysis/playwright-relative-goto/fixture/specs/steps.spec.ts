import { test } from '@playwright/test'
import { cartPage } from '../cart-page'

test('step opens the native fixture', async ({ page, browser }) => {
  await test.step('nested helper', async () => {
    await page.goto('tools')
  })
  await test.step('keep captured fixture', async (step) => {
    step.skip(false, 'open the tools page')
    await page.goto('./tools')
  })
  await test.step('local replacement', async (step) => {
    step.skip(false, 'open the cart page')
    const page = await cartPage(browser)
    await page.goto('42')
  })
})
