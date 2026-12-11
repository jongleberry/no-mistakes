import { expect, test } from 'vitest'
import { light } from '../ambient'

test('loads the module dynamically', async () => {
  const ambient = await import('../ambient')
  expect(ambient.light).toBe(light)
})
