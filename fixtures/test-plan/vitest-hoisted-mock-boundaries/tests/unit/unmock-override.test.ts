import { describe, expect, it, vi } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

vi.unmock('../../src/client.ts')

describe('unmock override', () => {
  it('runs real client', async () => {
    expect(await loadItem('1')).toBe('req:1')
  })
})
