import { describe, expect, it, vi } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

vi.mock(import('../../src/client.ts'), () => ({
  fetchItem: vi.fn().mockResolvedValue('direct-mock'),
}))

describe('fully mocked direct', () => {
  it('uses direct hoisted mock', async () => {
    expect(await loadItem('1')).toBe('direct-mock')
  })
})
