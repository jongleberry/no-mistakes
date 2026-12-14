import { expect, test } from 'vitest'
import { starValue } from '../src/star.ts'

test('star spread', () => {
  expect(starValue).toBe('star')
})
