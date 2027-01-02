import { vi } from 'vitest'

export async function read(path: string) {
  const original = await vi.importActual<{ mint: string }>(path)
  return original.mint
}
