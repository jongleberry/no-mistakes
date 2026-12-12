import { expect, test } from 'vitest'
import { label } from '../src/invoked-entry'

test('observes localRequired through the label barrel', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'localRequired')).toBe('ready')
})
