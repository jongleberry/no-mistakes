import { expect, test } from 'vitest'
import { label } from '../src/meters'

test('reads the label without constructing a meter', () => {
  expect(label).toBe('lamp')
})
