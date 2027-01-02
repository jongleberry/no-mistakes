import { vi } from 'vitest'
vi.mock(import('./b'), () => ({ other: () => 0 }))
