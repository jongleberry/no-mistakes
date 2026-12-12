import { expect, test } from 'vitest'
import { label } from '../src/order'

test('observes the last registration without formatting', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureOrder')).toBe('registered')
})
