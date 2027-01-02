import { test as base, type Page } from '@playwright/test'
const myTest = base.extend<{ secondaryPage: Page }>({
  secondaryPage: async ({ browser }, use) => {
    const context = await browser.newContext()
    const page = await context.newPage()
    await use(page)
    await context.close()
  },
})
myTest('same-file custom page fixture', async ({ secondaryPage: tab }) => {
  await tab.request.post('/api/items')
})
