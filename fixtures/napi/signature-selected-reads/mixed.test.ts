import { vi } from 'vitest'
import { run } from './b'
vi.mock(import('./b'), () => ({ other: () => 0 }))
run()
