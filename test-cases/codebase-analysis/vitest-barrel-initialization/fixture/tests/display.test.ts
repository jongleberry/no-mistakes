import { expect, test } from 'vitest'
import { label } from '../src/display'

test('imports only the label', () => {
  expect(label).toBe('lamp')
})
