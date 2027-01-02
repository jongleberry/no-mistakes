import { vi } from 'vitest'
import { run } from './through.mts'
vi.mock(import('external-analyzer', { with: { type: 'json' } }), () => ({
  analyzeProject: vi.fn(),
}))
run()
