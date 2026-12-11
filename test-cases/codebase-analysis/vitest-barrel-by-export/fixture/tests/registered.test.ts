import { expect, test } from 'vitest'
import { light } from '../ambient/registered'

test('registers the ambient theme', () => {
  expect(light).toBe('#ffffff')
  expect(Reflect.get(globalThis, 'fixtureTheme')).toBe('ambient')
})
