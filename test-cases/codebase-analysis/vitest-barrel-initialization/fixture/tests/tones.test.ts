import { expect, test } from 'vitest'
import { tones } from '../src/colors'

test('reads the available tones', () => {
  expect(tones).toEqual(['blue'])
})
