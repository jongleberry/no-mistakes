import { expect, test } from 'bun:test'
import { size } from './size'

test('size', () => expect(size).toBe(4))
