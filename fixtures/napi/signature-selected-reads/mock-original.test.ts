import { vi } from 'vitest'
vi.mock(import('./b'), async original => ({ value: (await original()).run() }))
