import { expect, test } from 'vitest'
import { label } from '../src/idle'

test('reads the label without constructing a standby lamp', () => {
  expect(label).toBe('lamp')
})
