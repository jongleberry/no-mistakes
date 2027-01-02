import { vi } from 'vitest'
import { alpha } from '../src/api'

const { mockAlpha } = vi.hoisted(() => ({
  mockAlpha: makeMock(),
}))

vi.mock(import('../src/api'), () => ({
  alpha: mockAlpha,
}))

alpha()
