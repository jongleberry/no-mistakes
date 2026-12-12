import { expect, test } from 'vitest'
import { label } from '../src/request'

test('reads the request label', () => {
  expect(label).toBe('lamp')
})
