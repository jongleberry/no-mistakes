import { vi } from 'vitest'

const { mockAlpha, mockBeta: renamedBeta } = vi.hoisted(() => ({
  mockAlpha: vi.fn(),
  mockBeta: vi.fn(() => 1),
}))

vi.mock(
  import('../src/api'),
  () =>
    ({
      alpha: mockAlpha,
      beta: renamedBeta,
      gamma: vi.fn(),
    }) as unknown as typeof import('../src/api'),
)
