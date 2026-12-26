import { test as run } from '@playwright/test'

const test = run
const cms = {
  newPage: () => 'draft',
  newContext: () => 'local',
  launchPersistentContext: () => 'preview',
}

test('manual content operations', async ({ page }) => {
  cms.newPage()
  cms.newContext()
  cms.launchPersistentContext()
  await page.goto('tools')
})
