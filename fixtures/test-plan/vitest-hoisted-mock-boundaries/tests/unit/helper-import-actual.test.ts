import { describe, expect, it } from 'vitest'
import { loadItem } from '../../src/consumer.ts'
import { loadRealClient } from '../../src/actual-helper.ts'

describe('helper importActual', () => {
  it('loads real client via helper', async () => {
    const client = await loadRealClient()
    expect(await client.fetchItem('1')).toBe('req:1')
    await expect(loadItem('1')).rejects.toThrow('mocked in setup')
  })
})
