import { expect, test } from 'vitest'
import { label } from '../src/resource-entry'

test('observes lampSetting through the label barrel', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'lampSetting')).toBe('ready')
})
