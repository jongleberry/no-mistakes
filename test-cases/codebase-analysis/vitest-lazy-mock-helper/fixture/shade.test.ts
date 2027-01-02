import { expect, test } from 'vitest'
import { read } from './helper'

test('compares shades', async () => {
  const { blush } = await import('./paints')
  expect(blush).not.toBe(await read('./paints'))
})
