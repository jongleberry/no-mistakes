import { expectTypeOf, test } from 'vitest'
import type { Count } from '../index'

test('count is a number', () => {
  expectTypeOf<Count>().toEqualTypeOf<number>()
})
