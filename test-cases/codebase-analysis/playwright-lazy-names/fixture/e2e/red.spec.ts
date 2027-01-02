import { test, expect } from '@playwright/test'
test('red', async () => {
  const { red } = await import('../colors')
  expect(red()).toBe(1)
})
