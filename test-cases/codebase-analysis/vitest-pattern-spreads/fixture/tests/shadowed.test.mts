import { expect, test } from 'vitest'
import { shadowedValue } from '../src/shadowed.ts'

test('shadowed', () => {
  expect(shadowedValue).toBe('shadowed')
})
