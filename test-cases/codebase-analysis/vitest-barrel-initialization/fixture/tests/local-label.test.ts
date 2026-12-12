import { expect, test } from 'vitest'
import { label } from '../src/local-loaders'

test('does not invoke the loaders', () => {
  expect(label).toBe('lamp')
})
