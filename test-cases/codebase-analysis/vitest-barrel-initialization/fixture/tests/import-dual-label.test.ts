import { expect, test } from 'vitest'
import { importDualLabel } from '../src/import-dual-barrel'

test('uses the import label beside the dual loader', () => {
  expect(importDualLabel).toBe('import-dual')
})
