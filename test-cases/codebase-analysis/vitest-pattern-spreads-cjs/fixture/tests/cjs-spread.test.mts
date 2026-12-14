import { expect, test } from 'vitest'
import { cjsValue } from '../src/cjs.ts'

test('cjs spread', () => {
  expect(cjsValue).toBe('cjs')
})
