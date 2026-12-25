import { expect, test } from 'vitest'
import { tax } from './tax'

test('tax', () => {
  expect(tax(100)).toBe(20)
})
