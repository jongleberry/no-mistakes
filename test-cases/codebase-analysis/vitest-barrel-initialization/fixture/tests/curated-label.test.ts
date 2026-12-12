import { expect, test } from 'vitest'
import { label } from '../src/curated'

test('uses the curated label', () => {
  expect(label).toBe('lamp')
  expect(Reflect.get(globalThis, 'fixtureSwatch')).toBe('amber')
})
