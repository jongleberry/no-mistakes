import { vi } from 'vitest'

vi.mock(
  import('../src/api', { with: {} }),
  () =>
    ({
      alpha: vi.fn(),
    }) as unknown as typeof import('../src/api'),
)
