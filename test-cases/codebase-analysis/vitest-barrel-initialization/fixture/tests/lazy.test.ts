import { expect, test } from 'vitest'
import { loadLamp } from '../src/loaders'

test('loads the lamp on demand', async () => {
  const { lamp } = await loadLamp()
  expect(lamp).toBe('lit')
})
