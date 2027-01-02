import { vi } from 'vitest'
import { run } from './through.mts'
const { analyzeProject, other: renamed } = vi.hoisted(() => ({
  analyzeProject: vi.fn<() => void>(),
  other: vi.fn(),
}))
vi.mock(import('external-analyzer'), () => ({ analyzeProject, other: renamed }))
run()
