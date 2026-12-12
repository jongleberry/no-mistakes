import { expect, test } from 'vitest'
import { label } from '../src/via-apply-entry'

test('observes localRequired through the label barrel', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'localRequired')).toBe('ready')
})
