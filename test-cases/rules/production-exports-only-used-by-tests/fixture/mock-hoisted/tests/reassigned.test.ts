import { vi } from 'vitest'
import { alpha } from '../src/api'

let { mockAlpha } = vi.hoisted(() => ({
  mockAlpha: vi.fn(),
}))
mockAlpha = vi.fn()

vi.mock(import('../src/api'), () => ({
  alpha: mockAlpha,
}))

alpha()
