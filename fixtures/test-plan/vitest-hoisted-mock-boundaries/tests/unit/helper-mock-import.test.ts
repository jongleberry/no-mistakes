import { describe, expect, it } from 'vitest'
import { HELPER_TAG } from '../../src/mock-helper.ts'

describe('helper mock import', () => {
  it('imports only helper mock', () => {
    expect(HELPER_TAG).toBe('mocked')
  })
})
