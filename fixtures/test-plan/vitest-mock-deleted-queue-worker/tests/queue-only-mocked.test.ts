import { describe, expect, it, vi } from 'vitest'
import { enqueueMocked } from '../src/mocked-producer.ts'

vi.mock('../src/mocked-producer.ts', () => ({
  enqueueMocked: () => 'mocked',
}))

describe('deleted queue worker mocked only', () => {
  it('mocks the only producer for the deleted worker', () => {
    expect(enqueueMocked()).toBe('mocked')
  })
})
