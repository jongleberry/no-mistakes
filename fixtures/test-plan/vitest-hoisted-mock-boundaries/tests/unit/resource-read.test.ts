import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

describe('resource read', () => {
  it('reads mocked source text from disk', async () => {
    const text = readFileSync(new URL('../../src/client.ts', import.meta.url), 'utf8')
    expect(text).toContain('fetchItem')
    await expect(loadItem('1')).rejects.toThrow('mocked in setup')
  })
})
