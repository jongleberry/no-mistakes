import { expect, test } from 'vitest'
import { label } from '../src/tools'

test('reads the tools label', () => {
  expect(label).toBe('lamp')
})
