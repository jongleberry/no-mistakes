import { describe, expect, it, vi } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

vi.mock(import('../../src/client.ts'), async importOriginal => ({
  ...(await importOriginal()),
}))

describe('partial mock override', () => {
  it('runs real client', async () => {
    expect(await loadItem('1')).toBe('req:1')
  })
})
