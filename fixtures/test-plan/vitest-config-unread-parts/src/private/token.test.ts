import { expect, test } from 'vitest'

test('token', async () => {
  expect(await import('./token')).toBeDefined()
})
