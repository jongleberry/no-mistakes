import { vi } from 'vitest'
vi.doMock(import('./b'), () => ({ other: () => 0 }))
