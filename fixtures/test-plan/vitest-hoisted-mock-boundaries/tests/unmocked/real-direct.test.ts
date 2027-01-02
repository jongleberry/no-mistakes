import { describe, expect, it } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

describe('real direct', () => {
  it('runs real client', async () => {
    expect(await loadItem('1')).toBe('req:1')
  })
})
