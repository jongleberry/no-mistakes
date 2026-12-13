import { expect, test } from 'vitest'
import { Child, makePanel } from '../src/display'

test('reads on construction', () => {
  expect(new Child().inherited.trim()).toBe('base')
  expect(makePanel().value.trim()).toBe('panel')
})
