import { jest as runner, test } from '@jest/globals'
const jest = {}
Object.assign(jest, runner)
jest.unstable_mockModule('two', () => ({}))
test('populates the receiver', async () => await import('two'))
