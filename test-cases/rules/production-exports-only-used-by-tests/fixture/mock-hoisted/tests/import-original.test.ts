import { vi } from 'vitest'
import { alpha } from '../src/api'

vi.mock(import('../src/api'), async importOriginal => ({
  ...(await importOriginal()),
  alpha: vi.fn(),
}))

alpha()
