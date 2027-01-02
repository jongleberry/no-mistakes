import { expectTypeOf, test } from 'vitest'
import type { fetchItem } from '../../src/client.ts'

test('typecheck test sees client types', () => {
  expectTypeOf<typeof fetchItem>().toBeFunction()
})
