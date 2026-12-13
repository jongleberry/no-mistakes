import { expect, test } from 'vitest'
import * as consumer from '../src/require-barrel-consumer.cjs'

test('uses the label beside the require-selected barrel', () => {
  expect(consumer.requireBarrelStatus).toBe('ready-require-barrel')
})
