import * as framework from 'vitest'
const { expect: vi } = framework
vi.doMock('two', () => ({}))
