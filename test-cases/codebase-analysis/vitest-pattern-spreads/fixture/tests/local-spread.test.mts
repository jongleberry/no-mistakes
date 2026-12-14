import { expect, test } from 'vitest'
import { localValue } from '../src/local.ts'

test('local spread', () => {
  expect(localValue).toBe('local')
})
