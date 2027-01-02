import { test } from './test-harness'

test('calls fetch on non-playwright fixtures', async ({ apiClient, helper }) => {
  await apiClient.fetch('/api/items')
  await helper.request.fetch('/api/items')
})
