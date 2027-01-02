import { vi } from 'vitest'
import { alpha } from '../src/api'

const { missing } = vi.hoisted(() => ({
  mockAlpha: vi.fn(),
}))

vi.mock(import('../src/api'), () => ({
  alpha: missing,
}))

alpha()
