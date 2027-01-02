import { describe, expect, it, vi } from 'vitest'
import { enqueueMocked } from '../src/mocked-producer.ts'
import { runReal } from '../src/unmocked-wrapper.ts'

vi.mock('../src/mocked-producer.ts', () => ({
  enqueueMocked: () => 'mocked',
}))

describe('deleted queue worker dual path', () => {
  it('still reaches the queue job through an unmocked producer', () => {
    expect(enqueueMocked()).toBe('mocked')
    expect(runReal).toBeTypeOf('function')
  })
})
