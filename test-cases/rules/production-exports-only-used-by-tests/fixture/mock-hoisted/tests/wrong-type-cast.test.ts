import { vi } from 'vitest'

vi.mock(
  import('./proven.test'),
  () => ({}) as unknown as typeof import('../src/api'),
)
