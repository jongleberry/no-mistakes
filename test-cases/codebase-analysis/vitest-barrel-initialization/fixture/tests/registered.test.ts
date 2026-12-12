import { expect, test } from 'vitest'
import { label } from '../src/registered'

test('runs lamp registration on import', () => {
  expect(Reflect.get(globalThis, 'fixtureLamp')).toBe('lit')
  expect(label).toBe('lamp')
})
