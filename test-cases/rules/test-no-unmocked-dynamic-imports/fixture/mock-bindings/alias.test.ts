import { test, vi as runner } from 'vitest'
const vi = runner
vi.mock('two', () => ({}))
test('uses an immutable alias', async () => await import('two'))
