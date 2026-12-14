import { expect, test } from 'vitest'
import { singleValue } from '../src/single.ts'

test('single', () => {
  expect(singleValue).toBe('single')
})
