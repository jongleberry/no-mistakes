import { test } from './fixtures'
test('non-page helper negative control', async ({ helper }) => {
  helper.request.post('/api/items')
})
