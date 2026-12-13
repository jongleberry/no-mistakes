import { expect, test } from 'vitest'
import { getPalette, getTheme } from '../src/display'

test('reads the theme', () => {
  expect(getTheme()).toBe('light')
  expect(getPalette()).toBe('warm')
})
