import { expect, test } from 'vitest'
import { swatch } from './tools'

test('warm', async () => expect(await swatch()).toBe('coral'))
