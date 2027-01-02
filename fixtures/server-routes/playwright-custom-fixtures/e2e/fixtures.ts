import { test as base, type Page } from '@playwright/test'

type FakeHelper = { request: { post: (url: string) => void } }

export const test = base.extend<{ secondaryPage: Page; helper: FakeHelper }>({
  secondaryPage: async ({ browser }, use) => {
    const context = await browser.newContext()
    const page = await context.newPage()
    await use(page)
    await context.close()
  },
  helper: async ({}, use) => {
    await use({ request: { post: () => {} } })
  },
})
