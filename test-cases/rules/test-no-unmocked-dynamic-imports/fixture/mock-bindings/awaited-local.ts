const { expect: jest } = await import('@jest/globals')
jest.unstable_mockModule('two', () => ({}))
await import('two')
