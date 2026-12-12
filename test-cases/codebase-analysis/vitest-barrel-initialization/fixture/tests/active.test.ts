import { expect, test } from 'vitest'
import { label } from '../src/active'

test('constructs the launcher when loading the label', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureBoot')).toBe('ready')
})
