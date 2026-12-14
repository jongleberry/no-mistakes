import { expect, test } from 'vitest'
import { memberValue } from '../src/member.ts'

test('member spread', () => {
  expect(memberValue).toBe('member')
})
