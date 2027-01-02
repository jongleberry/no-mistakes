import { test as base, type Page } from '@playwright/test'
type All = Base & { extra: string }
type Base = { secondaryPage: Page }
type Loop = Loop & { ignored: string }
const myTest = base.extend<All & Loop>({
  secondaryPage: async ({ browser }, use) => {
    const context = await browser.newContext()
    const page = await context.newPage()
    await use(page)
    await context.close()
  },
  extra: 'ok',
  ignored: 'ok',
})
myTest('forward alias fixture', async ({ secondaryPage }) => {
  await secondaryPage.request.post('/api/items')
})
