import { expect, test } from 'vitest'
import * as ambient from '../ambient'

test('reads the namespace', () => {
  expect(ambient.light).toBe('#ffffff')
})
