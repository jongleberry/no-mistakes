import { expect, test } from 'vitest'
import { label } from '../src/via-call-entry'

test('observes localBoot through the label barrel', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'localBoot')).toBe('ready')
})
