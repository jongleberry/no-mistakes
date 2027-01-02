import { describe, expect, it } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

function fakeMock(vi: { mock: (spec: string, factory: () => unknown) => void }) {
  vi.mock('../../src/client.ts', () => ({}))
}

describe('shadowed vi', () => {
  it('runs real client', async () => {
    fakeMock({ mock: () => {} })
    expect(await loadItem('1')).toBe('req:1')
  })
})
