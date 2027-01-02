import { vi } from 'vitest'
import { run } from './through.mts'
const { analyzeProject } = vi.hoisted(() => ({ analyzeProject: vi.fn(() => ({})) }))
vi.mock(import('external-analyzer'), () => ({ analyzeProject }))
run()
