import * as framework from 'vitest'
const vi = framework.vi
vi.doMock('two', () => ({}))
framework.test('uses a namespace', async () => await import('two'))
