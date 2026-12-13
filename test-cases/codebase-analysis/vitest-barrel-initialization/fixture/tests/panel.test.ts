import { expect, test } from 'vitest'
import { makePanel } from '../src/display'

test('reads on construction', () => {
  expect(makePanel().value.trim()).toBe('panel')
})
