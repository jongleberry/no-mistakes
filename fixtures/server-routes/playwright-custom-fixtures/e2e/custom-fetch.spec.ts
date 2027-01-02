import { test } from './fixtures'

test('uses fetch on imported custom playwright fixtures', async ({ secondaryPage, helper }) => {
  await secondaryPage.request.fetch('/api/items', { method: 'POST' })
  await helper.request.post('/api/items')
})
