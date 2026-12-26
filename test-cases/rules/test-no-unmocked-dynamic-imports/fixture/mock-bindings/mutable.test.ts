import { jest as runner, test } from '@jest/globals'
let jest = runner
jest.unstable_mockModule('two', () => ({}))
test('loads the module', async () => await import('two'))
jest = runner
