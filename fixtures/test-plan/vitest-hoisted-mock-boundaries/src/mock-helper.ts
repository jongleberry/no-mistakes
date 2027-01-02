import { vi } from 'vitest'

vi.mock(import('./client.ts'), () => ({
  fetchItem: vi.fn().mockResolvedValue('helper-mock'),
}))

export const HELPER_TAG = 'mocked'
