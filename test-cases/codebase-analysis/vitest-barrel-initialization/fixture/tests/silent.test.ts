import { expect, test } from 'vitest'
import { label } from '../src/silent'

test('reads the label without registration', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureOrder')).toBeUndefined()
})
