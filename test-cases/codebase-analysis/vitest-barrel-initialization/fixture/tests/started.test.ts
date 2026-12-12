import { expect, test } from 'vitest'
import { label } from '../src/started'

test('waits for registration when loading the label', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureBoot')).toBe('ready')
})
