import * as framework from 'vitest'
const { vi } = framework
vi.doMock('two', () => ({}))
framework.test('extracts a namespace member', async () => await import('two'))
