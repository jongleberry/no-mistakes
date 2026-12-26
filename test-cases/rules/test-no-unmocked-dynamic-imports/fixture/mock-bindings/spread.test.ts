import { jest as runner, test } from '@jest/globals'
const jest = { ...runner }
jest.unstable_mockModule('two', () => ({}))
test('copies the runner', async () => await import('two'))
