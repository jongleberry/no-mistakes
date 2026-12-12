import { expect, test } from 'vitest'
import { makeMeter } from '../src/meters'

test('loads both settings on construction', async () => {
  const meter = makeMeter()
  expect((await meter.scale).default.step).toBe(2)
  expect((await meter.range).default.limit).toBe(8)
})
