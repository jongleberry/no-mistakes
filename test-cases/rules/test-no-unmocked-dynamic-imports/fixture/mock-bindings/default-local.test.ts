import { test } from 'vitest'
import jest from './local'
jest.unstable_mockModule('two', () => ({}))
test('loads the local export', async () => await import('two'))
