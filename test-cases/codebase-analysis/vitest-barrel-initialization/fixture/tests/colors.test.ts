import { expect, test } from 'vitest'
import { label } from '../src/colors'

test('reads the color label', () => {
  expect(label).toBe('lamp')
})
