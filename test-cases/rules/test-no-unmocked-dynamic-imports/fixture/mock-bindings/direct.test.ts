import { test, vi } from 'vitest'

vi.mock('two', () => ({}))
test('load', async () => await import('two'))
