import { expect, test } from 'vitest'
import { label } from '../src/asset-entry'

test('observes lampConfig through the label barrel', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'lampConfig')).toBe('ready')
})
