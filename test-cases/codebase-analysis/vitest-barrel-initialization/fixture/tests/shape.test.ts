import { expect, test } from 'vitest'
import type { Shape } from '../src/registered'

test('checks a shape width', () => {
  const shape: Shape = { width: 3 }
  expect(shape.width).toBe(3)
})
