import { test, expect as vi } from 'vitest'
vi.mock('two', () => ({}))
test('unrelated export', async () => await import('two'))
