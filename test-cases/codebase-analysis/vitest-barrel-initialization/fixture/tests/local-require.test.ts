import { expect, test } from 'vitest'
import { label } from '../src/local-require-entry'

test('observes localRequired through the label barrel', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'localRequired')).toBe('ready')
})
