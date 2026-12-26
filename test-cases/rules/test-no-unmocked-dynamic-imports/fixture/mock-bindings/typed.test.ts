import { test } from 'vitest'

test('load', async () => {
  const jest = { mock: (value: Promise<unknown>) => value }
  await jest.mock(import('three'))
})
