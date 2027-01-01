import { vi } from 'vitest'
vi.mock(import('./b'), async () => ({ value: (await vi.importActual<typeof import('./b')>('./b')).run() }))
