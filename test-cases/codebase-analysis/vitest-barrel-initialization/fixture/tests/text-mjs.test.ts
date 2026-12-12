import { expect, test } from 'vitest'
import { label } from '../src/text-mjs'

test('reads the mjs text label', () => {
  expect(label).toBe('lamp')
})
