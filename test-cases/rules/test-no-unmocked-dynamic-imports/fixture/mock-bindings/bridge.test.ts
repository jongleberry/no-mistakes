import { test } from 'vitest'
const { jest } = require('./bridge.cjs')
jest.mock('two', () => ({}))
test('loads the bridge', async () => await import('two'))
