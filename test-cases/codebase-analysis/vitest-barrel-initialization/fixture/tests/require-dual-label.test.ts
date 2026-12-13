import { expect, test } from 'vitest'
import { requireDualLabel } from '../src/require-dual-barrel'

test('uses the require label beside the dual loader', () => {
  expect(requireDualLabel).toBe('require-dual')
})
