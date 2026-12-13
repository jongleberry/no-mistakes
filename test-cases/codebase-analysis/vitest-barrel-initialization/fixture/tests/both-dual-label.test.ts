import { expect, test } from 'vitest'
import { bothDualLabel } from '../src/both-dual-barrel'

test('uses the label beside a module with both load kinds', () => {
  expect(bothDualLabel).toBe('both-dual')
})
