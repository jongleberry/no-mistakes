import { expect, test } from 'vitest'
import { label } from '../src/inline-entry'

test('waits for inline registration when loading the label', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureBoot')).toBe('ready')
})
