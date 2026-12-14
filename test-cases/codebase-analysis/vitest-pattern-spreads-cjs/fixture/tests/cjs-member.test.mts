import { expect, test } from 'vitest'
import { cjsMemberValue } from '../src/cjs-member.ts'

test('cjs member spread', () => {
  expect(cjsMemberValue).toBe('cjs-member')
})
