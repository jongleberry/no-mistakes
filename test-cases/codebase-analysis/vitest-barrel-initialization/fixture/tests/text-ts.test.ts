import { expect, test } from 'vitest'
import { label } from '../src/text-ts'

test('reads the ts text label', () => {
  expect(label).toBe('lamp')
})
