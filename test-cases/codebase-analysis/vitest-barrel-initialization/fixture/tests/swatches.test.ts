import { expect, test } from 'vitest'
import { swatches } from '../src/curated'

test('uses the warm swatch', () => {
  expect(swatches.warm).toEqual(['amber'])
})
