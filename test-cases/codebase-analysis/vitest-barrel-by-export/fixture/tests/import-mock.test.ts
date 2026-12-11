import { expect, test, vi } from 'vitest'
import { light } from '../ambient'

test('loads the mocked module', async () => {
  const mocked = await vi.importMock<Record<string, string>>('../ambient')
  expect(mocked.light).toBe(light)
  expect(mocked.dark).toBe('#000000')
})
