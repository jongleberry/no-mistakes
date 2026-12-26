import { jest as runner, test } from '@jest/globals'
const jest = { mock: (name, registration = runner.mock(name)) => {} }
jest.mock('two')
test('registers in a default parameter', async () => await import('two'))
