import { test } from 'vitest'
import jest from './framework'
jest.unstable_mockModule('two', () => ({}))
test('loads the default export', async () => await import('two'))
