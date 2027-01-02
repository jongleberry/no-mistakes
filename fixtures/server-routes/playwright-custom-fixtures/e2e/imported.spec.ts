import { test } from './fixtures'
test('imported custom page fixture', async ({ secondaryPage: tab }) => {
  await tab.request.post('/api/items')
})
