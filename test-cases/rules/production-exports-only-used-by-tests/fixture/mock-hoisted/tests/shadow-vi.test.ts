import { alpha } from '../src/api'

const vi = {
  hoisted: (fn: () => unknown) => fn(),
  fn: () => () => 1,
  mock: (..._args: unknown[]) => undefined,
}

const { mockAlpha } = vi.hoisted(() => ({
  mockAlpha: vi.fn(),
}))

vi.mock(import('../src/api'), () => ({
  alpha: mockAlpha,
}))

alpha()
