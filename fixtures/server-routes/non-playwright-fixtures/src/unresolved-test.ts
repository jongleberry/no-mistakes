import { test } from './does-not-exist'

test('unresolved module does not warn on non-playwright fixtures', async ({ helper, db }: any) => {
  await helper.get('/api/items')
  await db.delete('/api/items')
})
