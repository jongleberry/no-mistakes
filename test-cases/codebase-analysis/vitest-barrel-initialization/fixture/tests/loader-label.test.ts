import { expect, test } from 'vitest'
import { label } from '../src/loaders'

test('uses the label beside the loader', () => {
  expect(label).toBe('lamp')
})
