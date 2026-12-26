import { jest as runner, test } from '@jest/globals'
function register(jest: typeof runner) {
  jest.unstable_mockModule('two', () => ({}))
}
register(runner)
test('uses the parameter', async () => await import('two'))
