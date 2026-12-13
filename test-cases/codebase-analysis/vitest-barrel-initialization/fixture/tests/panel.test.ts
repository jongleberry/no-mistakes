import { expect, test } from 'vitest'
import { Child, makeDynamicPanel, makePanel } from '../src/display'

test('reads on construction', () => {
  expect(new Child().inherited.trim()).toBe('base')
  expect(makePanel().value.trim()).toBe('panel')
  expect(makeDynamicPanel().child.value.trim()).toBe('dynamic-sibling')
})
