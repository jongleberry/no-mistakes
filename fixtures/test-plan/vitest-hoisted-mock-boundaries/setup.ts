import { vi } from 'vitest'

vi.mock(import('./src/client.ts'), () => ({
  fetchItem: vi
    .fn<typeof import('./src/client.ts').fetchItem>()
    .mockRejectedValue(new Error('mocked in setup')),
}))
