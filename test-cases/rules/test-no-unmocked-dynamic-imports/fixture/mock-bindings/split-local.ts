const framework = require('vitest')
const vi = framework.expect
vi.doMock('two', () => ({}))
