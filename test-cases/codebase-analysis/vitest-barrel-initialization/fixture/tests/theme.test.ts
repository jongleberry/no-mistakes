import { expect, test } from 'vitest'
import { getTheme } from '../src/display'

test('reads the theme', () => {
  expect(getTheme()).toBe('light')
})
