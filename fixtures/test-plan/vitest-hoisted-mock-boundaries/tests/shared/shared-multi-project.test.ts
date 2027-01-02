import { describe, expect, it } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

describe('shared across mocked and unmocked projects', () => {
  it('runs in both projects', async () => {
    expect(typeof loadItem).toBe('function')
  })
})
