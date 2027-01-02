import { vi } from 'vitest'
import { alpha } from '../src/api'

const { mockAlpha = vi.fn() } = vi.hoisted(() => ({
  mockAlpha: vi.fn(),
}))

vi.mock(import('../src/api'), () => ({
  alpha: mockAlpha,
}))

alpha()
