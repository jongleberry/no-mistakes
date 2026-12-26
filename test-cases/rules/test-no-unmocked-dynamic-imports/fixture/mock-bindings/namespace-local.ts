import * as framework from 'vitest'
const vi = framework.expect
vi.doMock('two', () => ({}))
