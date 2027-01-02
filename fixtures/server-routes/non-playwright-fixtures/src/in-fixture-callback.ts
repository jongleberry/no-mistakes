import { test } from './test-harness'

test.extend({
  custom: async ({ apiClient, helper }, use) => {
    await apiClient.fetch('/api/items')
    await helper.request.fetch('/api/items')
    if (use) await use(null)
  },
})
