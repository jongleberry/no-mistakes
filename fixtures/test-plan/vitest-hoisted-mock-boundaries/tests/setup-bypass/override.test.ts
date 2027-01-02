import { describe, expect, it, vi } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

vi.mock(import('../../src/client.ts'), () => ({
  fetchItem: vi.fn().mockResolvedValue('test-mock'),
}))

describe('setup bypass precedes test mock', () => {
  it('setup loaded real client before test ran', async () => {
    expect(await loadItem('1')).toBe('test-mock')
  })
})
