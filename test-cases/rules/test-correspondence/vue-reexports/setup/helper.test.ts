import { expect, it } from 'vitest'
import { helper } from './Comp.vue'

it('calls the re-export', () => expect(helper()).toBe(42))
