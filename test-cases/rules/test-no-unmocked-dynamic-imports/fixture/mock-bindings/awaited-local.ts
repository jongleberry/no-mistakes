const { jest } = await import('another-runner')
jest.unstable_mockModule('two', () => ({}))
await import('two')
