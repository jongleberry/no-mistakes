import { test, vi } from 'vitest'

function helper(vi: { mock(name: string): void }) {
  vi.mock('two')
}

vi.mock(import('one'), () => ({}))
test('load', async () => {
  await import('one')
  await import('two')
})
