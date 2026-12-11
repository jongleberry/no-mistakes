import { expect, test } from 'vitest'
import { badge } from '../src/badge'

test('uses amber for the badge', () => {
  expect(badge).toBe('#ffbf00')
})
