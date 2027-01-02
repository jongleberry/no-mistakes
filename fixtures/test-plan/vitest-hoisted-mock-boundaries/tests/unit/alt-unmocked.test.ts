import { describe, expect, it } from 'vitest'
import { loadItem } from '../../src/consumer.ts'
import { directCall } from '../../src/direct-helper.ts'

describe('alt unmocked path', () => {
  it('still calls transport directly', async () => {
    expect(directCall('1')).toBe('req:1')
    await expect(loadItem('1')).rejects.toThrow('mocked in setup')
  })
})
