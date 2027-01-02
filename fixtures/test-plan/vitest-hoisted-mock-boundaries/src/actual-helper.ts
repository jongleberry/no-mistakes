import { vi } from 'vitest'

export async function loadRealClient() {
  return vi.importActual<typeof import('./client.ts')>('./client.ts')
}
