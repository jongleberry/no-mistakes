import { test, expect } from '@playwright/test'
test('mixed', async () => {
  const { blue } = await import('../colors')
  const colors = await import('../colors')
  expect(colors[process.env.COLOR ?? 'red']()).toBeLessThan(blue())
})
