import { vi } from 'vitest'
import { alpha } from '../src/api'

const { mockAlpha, ...rest } = vi.hoisted(() => ({
  mockAlpha: vi.fn(),
}))

vi.mock(import('../src/api'), () => ({
  alpha: mockAlpha,
  ...rest,
}))

alpha()
