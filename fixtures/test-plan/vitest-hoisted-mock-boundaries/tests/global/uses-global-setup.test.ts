import { describe, expect, it } from 'vitest'

describe('global setup isolation', () => {
  it('depends on globalSetup which imports client directly', () => {
    expect(true).toBe(true)
  })
})
