import { expect, test } from 'vitest'
import { localMemberValue } from '../src/local-member.ts'

test('local member spread', () => {
  expect(localMemberValue).toBe('local-member')
})
