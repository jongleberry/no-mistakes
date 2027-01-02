import { vi } from 'vitest'
vi.doMock(import('./b'), async original => ({ value: (await original()).run() }))
