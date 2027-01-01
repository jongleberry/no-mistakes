import { vi } from 'vitest'
vi.doMock(import('./b'), async () => ({ value: (await vi.importActual<typeof import('./b')>('./b')).run() }))
