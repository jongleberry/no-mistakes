import { expect, test } from 'vitest'
import { label } from './label'

test('names the count', () => {
  expect(label(2)).toBe('2 items')
})
