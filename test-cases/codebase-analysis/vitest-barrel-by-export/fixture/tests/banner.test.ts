import { expect, test } from 'vitest'
import { banner } from '../src/banner'

test('uses the cool shade for the banner', () => {
  expect(banner).toBe('#007fff')
})
