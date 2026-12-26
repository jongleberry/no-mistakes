import { test } from 'vitest'
declare const jest: typeof import('@jest/globals').jest
jest.unstable_mockModule('two', () => ({}))
test('uses a declared global', async () => await import('two'))
