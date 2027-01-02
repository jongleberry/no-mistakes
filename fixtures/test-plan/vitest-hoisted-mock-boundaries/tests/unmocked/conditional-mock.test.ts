import { describe, expect, it, vi } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

if (process.env.MOCK_CLIENT === '1') {
  vi.mock('../../src/client.ts', () => ({}))
}

describe('conditional mock', () => {
  it('runs real client when flag is off', async () => {
    expect(await loadItem('1')).toBe('req:1')
  })
})
