import { expect, test } from 'vitest'
import { label } from '../src/chained-entry'

test('waits for chained registration when loading the label', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureBoot')).toBe('ready')
})
