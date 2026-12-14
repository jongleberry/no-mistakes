import { expect, test } from 'vitest'
import { importedValue } from '../src/imported.ts'

test('imported spread', () => {
  expect(importedValue).toBe('imported')
})
