import { expect, test } from 'vitest'
import { build } from '../src/tools'

test('uses the brightness on construction', () => {
  expect(build().setting).toBe(3)
})
