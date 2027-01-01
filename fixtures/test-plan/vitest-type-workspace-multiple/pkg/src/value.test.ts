import { expect, test } from 'vitest'
import { value } from '../src/value'

test('reads the exported value', () => {
  expect(value).toBe(3)
})
