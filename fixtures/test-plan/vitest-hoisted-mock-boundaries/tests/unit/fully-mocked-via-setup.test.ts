import { describe, expect, it } from 'vitest'
import { loadItem } from '../../src/consumer.ts'

describe('fully mocked via setup', () => {
  it('sees setup mock', async () => {
    await expect(loadItem('1')).rejects.toThrow('mocked in setup')
  })
})
