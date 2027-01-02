import { test as base, type Page } from '@playwright/test'
interface Extended extends Base {
  extra: string
}
interface Base {
  secondaryPage: Page
}
interface CycleA extends CycleB {}
interface CycleB extends CycleA {}
const myTest = base.extend<Extended & CycleA>({
  secondaryPage: async ({ browser }, use) => {
    const context = await browser.newContext()
    const page = await context.newPage()
    await use(page)
    await context.close()
  },
  extra: 'ok',
})
myTest('interface extends fixture', async ({ secondaryPage }) => {
  await secondaryPage.request.post('/api/items')
})
