import { expectTypeOf } from 'vitest'
import type { Value } from '../value'
expectTypeOf<Value>().toEqualTypeOf<number>()
