import { vi } from 'vitest'
import { run } from './through.mts'
vi.mock(import('external-analyzer'), () => ({ analyzeProject: vi.fn(() => ({})) }))
run()
