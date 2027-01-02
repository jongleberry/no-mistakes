import { vi } from 'vitest'
import { run } from './through.mts'
const mocks = vi.hoisted(() => ({ analyzeProject: vi.fn() }))
vi.mock(import('external-analyzer'), () => ({ analyzeProject: mocks.analyzeProject }))
run()
