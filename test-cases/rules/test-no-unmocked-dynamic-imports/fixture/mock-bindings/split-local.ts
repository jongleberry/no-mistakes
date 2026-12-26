const framework = require('another-runner')
const vi = framework.vi
vi.doMock('two', () => ({}))
