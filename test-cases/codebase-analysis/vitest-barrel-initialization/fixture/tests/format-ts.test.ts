import { expect, test } from 'vitest'
import { format } from '../src/text-ts'

test('formats the ts label', () => {
  expect(format()).toBe('LAMP')
})
