import { expect, test } from 'vitest'
import { format } from '../src/text-mjs'

test('formats the mjs label', () => {
  expect(format()).toBe('LAMP')
})
