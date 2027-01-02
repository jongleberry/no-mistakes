import { test } from './test-harness'

test.beforeEach(async ({ apiClient, helper }) => {
  await apiClient.fetch('/api/items')
  await helper.request.fetch('/api/items')
})
