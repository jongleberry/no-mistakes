import { expect, test } from 'vitest'
import { label } from '../src/evening'

test('reads the evening label', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureMode')).toBeUndefined()
})
