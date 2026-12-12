import { expect, test } from 'vitest'
import { loadBoot, loadRequired } from '../src/local-loaders'

test('uses both local loaders', async () => {
  expect((await loadBoot()).status).toBe('ready')
  expect(loadRequired().status).toBe('ready')
})
