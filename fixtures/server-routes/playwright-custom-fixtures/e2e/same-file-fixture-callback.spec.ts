import { test as base, type Page } from '@playwright/test'
const myTest = base.extend<{ secondaryPage: Page; seeded: string }>({
  secondaryPage: async ({ browser }, use) => {
    const context = await browser.newContext()
    const page = await context.newPage()
    await use(page)
    await context.close()
  },
  seeded: async ({ secondaryPage }, use) => {
    await secondaryPage.request.post('/api/items')
    await use('ok')
  },
})
myTest('uses sibling fixture', async ({ seeded }) => {
  void seeded
})
