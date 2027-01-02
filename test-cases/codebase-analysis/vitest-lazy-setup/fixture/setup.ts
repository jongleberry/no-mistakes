import { vi } from 'vitest'

vi.mock('./paints', async (importOriginal) => {
  const original = await importOriginal<{ mint: string }>()
  return { blush: original.mint }
})
