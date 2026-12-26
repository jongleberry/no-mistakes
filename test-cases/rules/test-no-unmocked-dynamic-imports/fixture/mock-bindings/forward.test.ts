import { jest as runner, test } from '@jest/globals'
const jest = { mock: (name: string) => runner.mock(name) }
jest.mock('two')
test('delegates registration', async () => await import('two'))
