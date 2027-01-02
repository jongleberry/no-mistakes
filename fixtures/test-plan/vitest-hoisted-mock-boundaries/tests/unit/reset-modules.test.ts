import { describe, expect, it, vi } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

describe('resetModules', () => {
  it('resets modules', async () => {
    vi.resetModules()
    await expect(loadItem('1')).rejects.toThrow('mocked in setup')
  })
})
