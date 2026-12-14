import { expect, test } from 'vitest'
import { dataValue } from '../src/data.ts'

test('data', () => {
  expect(dataValue).toBe('data')
})
