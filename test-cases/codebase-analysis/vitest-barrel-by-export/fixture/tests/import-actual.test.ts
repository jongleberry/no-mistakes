import { expect, test, vi } from 'vitest'
import { light } from '../ambient'

test('loads the actual module', async () => {
  const actual = await vi.importActual<Record<string, string>>('../ambient')
  expect(actual.light).toBe(light)
  expect(actual.dark).toBe('#000000')
  await vi.importActual('node:path')
})
